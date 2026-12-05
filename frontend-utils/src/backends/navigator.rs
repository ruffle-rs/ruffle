mod fetch;

use crate::backends::navigator::fetch::{Response, ResponseBody};
use crate::content::PlayingContent;
use async_channel::{Receiver, Sender, TryRecvError};
use async_io::Timer;
use futures_lite::FutureExt;
use reqwest::{Proxy, cookie, header};
use ruffle_core::backend::navigator::{
    AcceptedSocket, DatagramEvent, ErrorResponse, NavigationMethod, NavigatorBackend, OwnedFuture,
    Request, SocketMode, SuccessResponse, async_return, create_fetch_error, get_encoding,
};
use ruffle_core::indexmap::IndexMap;
use ruffle_core::loader::Error;
use ruffle_core::socket::{
    ConnectionState, DatagramHandle, ServerHandle, SocketAction, SocketHandle,
};
use std::collections::HashSet;
use std::fs::File;
use std::future::Future;
use std::io;
use std::io::ErrorKind;
use std::net::SocketAddr;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream, UdpSocket};
use tracing::warn;
use url::{ParseError, Url};

/// A connected socket: either a plain TCP stream, or one wrapped in TLS.
trait SocketStream: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> SocketStream for T {}

/// Why a socket could not be connected.
enum ConnectError {
    TimedOut,
    Io(io::Error),
    #[cfg(any(feature = "native-tls", feature = "rustls-tls"))]
    Tls(String),
}

/// Runs the TLS handshake on a connected stream, checking the server's
/// certificate against `host` with the platform's trust store.
#[cfg(feature = "native-tls")]
async fn tls_handshake(
    host: &str,
    stream: TcpStream,
) -> Result<Box<dyn SocketStream>, ConnectError> {
    use tokio_native_tls::{TlsConnector, native_tls};

    let connector =
        native_tls::TlsConnector::new().map_err(|e| ConnectError::Tls(e.to_string()))?;
    let stream = TlsConnector::from(connector)
        .connect(host, stream)
        .await
        .map_err(|e| ConnectError::Tls(e.to_string()))?;
    Ok(Box::new(stream))
}

/// Runs the TLS handshake on a connected stream with rustls, checking the
/// server's certificate against `host` with the platform's verifier.
#[cfg(all(feature = "rustls-tls", not(feature = "native-tls")))]
async fn tls_handshake(
    host: &str,
    stream: TcpStream,
) -> Result<Box<dyn SocketStream>, ConnectError> {
    use rustls_platform_verifier::ConfigVerifierExt;
    use tokio_rustls::TlsConnector;
    use tokio_rustls::rustls::ClientConfig;
    use tokio_rustls::rustls::pki_types::ServerName;

    // Like reqwest in these builds, this needs the crypto provider the app installed.
    if tokio_rustls::rustls::crypto::CryptoProvider::get_default().is_none() {
        return Err(ConnectError::Tls(
            "no rustls crypto provider is installed".to_string(),
        ));
    }
    let config =
        ClientConfig::with_platform_verifier().map_err(|e| ConnectError::Tls(e.to_string()))?;
    let name =
        ServerName::try_from(host.to_string()).map_err(|e| ConnectError::Tls(e.to_string()))?;
    let stream = TlsConnector::from(Arc::new(config))
        .connect(name, stream)
        .await
        .map_err(|e| ConnectError::Tls(e.to_string()))?;
    Ok(Box::new(stream))
}

pub trait NavigatorInterface: Clone + Send + 'static {
    fn navigate_to_website(&self, url: Url);

    fn open_file(&self, path: &Path) -> impl std::future::Future<Output = io::Result<File>> + Send;

    fn confirm_socket(
        &self,
        host: &str,
        port: u16,
    ) -> impl std::future::Future<Output = bool> + Send;
}

pub trait FutureSpawner<Err> {
    fn spawn(&self, future: OwnedFuture<(), Err>);
}

/// Implementation of `NavigatorBackend` for non-web environments that can call
/// out to a web browser.
pub struct ExternalNavigatorBackend<F: FutureSpawner<Error>, I: NavigatorInterface> {
    /// Sink for tasks sent to us through `spawn_future`.
    future_spawner: F,

    /// The url to use for all relative fetches.
    base_url: Url,

    // Client to use for network requests
    client: Option<Rc<reqwest::Client>>,

    socket_allowed: HashSet<String>,

    socket_mode: SocketMode,

    upgrade_to_https: bool,

    content: Rc<PlayingContent>,

    interface: I,
}

impl<F: FutureSpawner<Error>, I: NavigatorInterface> ExternalNavigatorBackend<F, I> {
    /// Construct a navigator backend with fetch and async capability.
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        mut base_url: Url,
        referer: Option<Url>,
        cookie: Option<String>,
        future_spawner: F,
        proxy: Option<Url>,
        upgrade_to_https: bool,
        socket_allowed: HashSet<String>,
        socket_mode: SocketMode,
        content: Rc<PlayingContent>,
        interface: I,
    ) -> Self {
        let mut builder = reqwest::ClientBuilder::new()
            .cookie_store(true)
            .user_agent(concat!(
                "Ruffle/",
                env!("CARGO_PKG_VERSION"),
                " (https://ruffle.rs)"
            ));

        if let Some(referer) = referer {
            let mut headers = header::HeaderMap::new();
            headers.insert(header::REFERER, referer.to_string().parse().unwrap());
            builder = builder.default_headers(headers);
        }

        if let Some(cookie) = cookie {
            let cookie_jar = cookie::Jar::default();
            cookie_jar.add_cookie_str(&cookie, &base_url);
            let cookie_store = std::sync::Arc::new(cookie_jar);
            builder = builder.cookie_provider(cookie_store)
        }

        if let Some(proxy) = proxy {
            match Proxy::all(proxy.clone()) {
                Ok(proxy) => {
                    builder = builder.proxy(proxy);
                }
                Err(e) => {
                    tracing::error!("Couldn't configure proxy {proxy}: {e}")
                }
            }
        }

        let client = builder.build().ok().map(Rc::new);

        // Force replace the last segment with empty. //

        if let Ok(mut base_url) = base_url.path_segments_mut() {
            base_url.pop().pop_if_empty().push("");
        }

        Self {
            future_spawner,
            client,
            base_url,
            upgrade_to_https,
            socket_allowed,
            socket_mode,
            content,
            interface,
        }
    }
}

impl<F: FutureSpawner<Error> + 'static, I: NavigatorInterface> NavigatorBackend
    for ExternalNavigatorBackend<F, I>
{
    fn navigate_to_url(
        &self,
        url: &str,
        _target: &str,
        vars_method: Option<(NavigationMethod, IndexMap<String, String>)>,
    ) {
        //TODO: Should we return a result for failed opens? Does Flash care?

        //NOTE: Flash desktop players / projectors ignore the window parameter,
        //      unless it's a `_layer`, and we shouldn't handle that anyway.
        let mut parsed_url = match self.resolve_url(url) {
            Ok(parsed_url) => parsed_url,
            Err(e) => {
                tracing::error!(
                    "Could not parse URL because of {}, the corrupt URL was: {}",
                    e,
                    url
                );
                return;
            }
        };

        let modified_url = match vars_method {
            Some((_, query_pairs)) if !query_pairs.is_empty() => {
                {
                    //lifetime limiter because we don't have NLL yet
                    let mut modifier = parsed_url.query_pairs_mut();

                    for (k, v) in query_pairs.iter() {
                        modifier.append_pair(k, v);
                    }
                }

                parsed_url
            }
            _ => parsed_url,
        };

        if modified_url.scheme() == "javascript" {
            tracing::warn!(
                "SWF tried to run a script on desktop, but javascript calls are not allowed"
            );
            return;
        }

        self.interface.navigate_to_website(modified_url);
    }

    fn fetch(&self, request: Request) -> OwnedFuture<Box<dyn SuccessResponse>, ErrorResponse> {
        // TODO: honor sandbox type (local-with-filesystem, local-with-network, remote, ...)
        let mut processed_url = match self.resolve_url(request.url()) {
            Ok(url) => url,
            Err(e) => {
                return async_return(Err(create_fetch_error(request.url(), e)));
            }
        };

        let client = self.client.clone();

        match processed_url.scheme() {
            "file" => {
                let content = self.content.clone();
                let interface = self.interface.clone();
                Box::pin(async move {
                    // We send the original url (including query parameters)
                    // back to ruffle_core in the `Response`
                    let response_url = processed_url.clone();
                    // Flash supports query parameters with local urls.
                    // SwfMovie takes care of exposing those to ActionScript -
                    // when we actually load a filesystem url, strip them out.
                    processed_url.set_query(None);

                    let contents = content.get_local_file(&processed_url, interface).await;

                    let response: Box<dyn SuccessResponse> = Box::new(Response {
                        url: response_url.to_string(),
                        response_body: ResponseBody::File(contents),
                        text_encoding: None,
                        status: 0,
                        redirected: false,
                    });

                    Ok(response)
                })
            }
            _ => Box::pin(async move {
                let client = client.ok_or_else(|| ErrorResponse {
                    url: processed_url.to_string(),
                    error: Error::FetchError("Network unavailable".to_string()),
                })?;

                let mut request_builder = match request.method() {
                    NavigationMethod::Get => client.get(processed_url.clone()),
                    NavigationMethod::Post => client.post(processed_url.clone()),
                };
                let (body_data, mime) = request.body().clone().unwrap_or_default();
                for (name, val) in request.headers().iter() {
                    request_builder = request_builder.header(name, val);
                }
                request_builder = request_builder.header("Content-Type", &mime);

                request_builder = request_builder.body(body_data);

                let response = spawn_tokio(request_builder.send()).await.map_err(|e| {
                    let inner = if e.is_connect() {
                        Error::InvalidDomain(processed_url.to_string())
                    } else {
                        Error::FetchError(e.to_string())
                    };
                    ErrorResponse {
                        url: processed_url.to_string(),
                        error: inner,
                    }
                })?;

                let url = response.url().to_string();
                let text_encoding = response
                    .headers()
                    .get("Content-Type")
                    .and_then(|content_type| content_type.to_str().ok())
                    .and_then(get_encoding);
                let status = response.status().as_u16();
                let redirected = *response.url() != processed_url;
                if !response.status().is_success() {
                    let error = Error::HttpNotOk(
                        format!("Got {}", response.status()),
                        status,
                        redirected,
                        response.content_length().unwrap_or_default(),
                    );
                    return Err(ErrorResponse { url, error });
                }

                let response: Box<dyn SuccessResponse> = Box::new(Response {
                    url,
                    response_body: ResponseBody::Network(Arc::new(Mutex::new(Some(response)))),
                    text_encoding,
                    status,
                    redirected,
                });
                Ok(response)
            }),
        }
    }

    fn resolve_url(&self, url: &str) -> Result<Url, ParseError> {
        match self.base_url.join(url) {
            Ok(url) => Ok(self.pre_process_url(url)),
            Err(error) => Err(error),
        }
    }

    fn spawn_future(&mut self, future: OwnedFuture<(), Error>) {
        self.future_spawner.spawn(future);
    }

    fn pre_process_url(&self, mut url: Url) -> Url {
        if self.upgrade_to_https && url.scheme() == "http" && url.set_scheme("https").is_err() {
            tracing::error!("Url::set_scheme failed on: {}", url);
        }
        url
    }

    fn supports_secure_sockets(&self) -> bool {
        cfg!(any(feature = "native-tls", feature = "rustls-tls"))
    }

    fn open_datagram_socket(
        &mut self,
        host: String,
        port: u16,
        outgoing: Receiver<(SocketAddr, Vec<u8>)>,
        events: Sender<DatagramEvent>,
    ) {
        let addr = format!("{host}:{port}");
        let is_allowed = self.socket_allowed.contains(&addr);
        let socket_mode = self.socket_mode;
        let interface = self.interface.clone();

        let future = Box::pin(async move {
            let allowed = match (is_allowed, socket_mode) {
                (false, SocketMode::Allow) | (true, _) => true,
                (false, SocketMode::Deny) => {
                    tracing::warn!(
                        "SWF tried to open a datagram socket, but opening a socket is not allowed"
                    );
                    false
                }
                (false, SocketMode::Ask) => interface.confirm_socket(&host, port).await,
            };

            // Resolve the host to an IPv4 address, bind a socket, and find the local
            // address that routes to it, which peers on the same network can use.
            let opened = async {
                if !allowed {
                    return None;
                }
                let remote = tokio::net::lookup_host((host.as_str(), port))
                    .await
                    .ok()?
                    .find(|address| address.is_ipv4())?;
                let socket = UdpSocket::bind("0.0.0.0:0").await.ok()?;
                let probe = UdpSocket::bind("0.0.0.0:0").await.ok()?;
                probe.connect(remote).await.ok()?;
                let mut local = probe.local_addr().ok()?;
                local.set_port(socket.local_addr().ok()?.port());
                Some((socket, remote, local))
            };
            let Some((socket, remote, local)) = opened.await else {
                warn!("Failed to open a datagram socket for {}:{}", host, port);
                let _ = events.send(DatagramEvent::Failed).await;
                return;
            };
            let opened = DatagramEvent::Opened {
                remote,
                local: vec![local],
            };
            if events.send(opened).await.is_err() {
                return;
            }
            let deliver = |from, data| {
                events
                    .try_send(DatagramEvent::Received { from, data })
                    .is_ok()
            };
            forward_datagrams(socket, outgoing, deliver).await;
        });

        tokio::spawn(future);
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
        // NOTE: Binding is synchronous, so the user can't be asked here. The socket
        // is only bound if sockets are allowed or its address is on the allow list.
        let listed = self.socket_allowed.contains(&address.to_string());
        if !listed && self.socket_mode != SocketMode::Allow {
            tracing::warn!(
                "SWF tried to bind a datagram socket, but opening a socket is not allowed"
            );
            return None;
        }

        let socket = std::net::UdpSocket::bind(address)
            .inspect_err(|err| warn!("Failed to bind a datagram socket to {}: {}", address, err))
            .ok()?;
        socket.set_nonblocking(true).ok()?;
        let local = socket.local_addr().ok()?;

        tokio::spawn(async move {
            if let Ok(socket) = UdpSocket::from_std(socket) {
                let deliver = |from, data| {
                    sender
                        .try_send(SocketAction::Datagram(handle, from, data))
                        .is_ok()
                };
                forward_datagrams(socket, outgoing, deliver).await;
            }
        });
        Some(local)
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
        // NOTE: Binding is synchronous, so the user can't be asked here. The socket
        // is only bound if sockets are allowed or its address is on the allow list.
        let listed = self.socket_allowed.contains(&address.to_string());
        if !listed && self.socket_mode != SocketMode::Allow {
            tracing::warn!(
                "SWF tried to bind a listening socket, but opening a socket is not allowed"
            );
            return None;
        }

        // Bind now and listen later, as these are separate calls in AS3.
        let socket = if address.is_ipv4() {
            TcpSocket::new_v4()
        } else {
            TcpSocket::new_v6()
        }
        .ok()?;
        socket
            .bind(address)
            .inspect_err(|err| warn!("Failed to bind a listening socket to {}: {}", address, err))
            .ok()?;
        let local = socket.local_addr().ok()?;

        tokio::spawn(async move {
            let Ok(backlog) = start.recv().await else {
                // The socket was closed before it started listening.
                return;
            };
            let backlog = if backlog > 0 { backlog as u32 } else { 128 };
            let listener = match socket.listen(backlog) {
                Ok(listener) => listener,
                Err(err) => {
                    warn!("Failed to listen on {}: {}", local, err);
                    return;
                }
            };

            loop {
                tokio::select! {
                    accepted = listener.accept() => match accepted {
                        Ok((stream, remote)) => {
                            let local = stream.local_addr().unwrap_or(local);
                            let (outgoing, receiver) = async_channel::unbounded();
                            let (attach, attached) = async_channel::bounded(1);
                            let accepted = AcceptedSocket {
                                local,
                                remote,
                                outgoing,
                                attach,
                            };
                            if !send_action(&sender, SocketAction::Accepted(handle, accepted)).await {
                                return;
                            }
                            let sender = sender.clone();
                            tokio::spawn(async move {
                                // The player gives the connection a handle once it made a
                                // `Socket` for it.
                                if let Ok(socket) = attached.recv().await {
                                    run_socket(Box::new(stream), socket, receiver, sender).await;
                                }
                            });
                        }
                        Err(err) => {
                            // An error that persists (e.g. too many open files) would
                            // otherwise make this loop spin.
                            warn!("Failed to accept a connection on {}: {}", local, err);
                            Timer::after(Duration::from_millis(100)).await;
                        }
                    },
                    again = start.recv() => {
                        if again.is_err() {
                            // The sender was dropped, so the socket was closed.
                            return;
                        }
                    }
                }
            }
        });
        Some(local)
    }

    fn datagram_route(&self, remote: SocketAddr) -> Option<std::net::IpAddr> {
        // NOTE: Connecting a UDP socket doesn't send anything, it only selects the route.
        let any = if remote.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        };
        let probe = std::net::UdpSocket::bind(any).ok()?;
        probe.connect(remote).ok()?;
        Some(probe.local_addr().ok()?.ip())
    }

    fn connect_socket(
        &mut self,
        host: String,
        port: u16,
        timeout: Duration,
        secure: bool,
        handle: SocketHandle,
        receiver: Receiver<Vec<u8>>,
        sender: Sender<SocketAction>,
    ) {
        if secure && !self.supports_secure_sockets() {
            warn!("Secure sockets need the native-tls or rustls-tls feature");
            let _ = sender.try_send(SocketAction::Connect(handle, ConnectionState::Failed));
            return;
        }

        let addr = format!("{host}:{port}");
        let is_allowed = self.socket_allowed.contains(&addr);
        let socket_mode = self.socket_mode;
        let interface = self.interface.clone();

        let future = Box::pin(async move {
            match (is_allowed, socket_mode) {
                (false, SocketMode::Allow) | (true, _) => {} // the process is allowed to continue. just dont do anything.
                (false, SocketMode::Deny) => {
                    // Just fail the connection.
                    let action = SocketAction::Connect(handle, ConnectionState::Failed);
                    let _ = send_action(&sender, action).await;

                    tracing::warn!(
                        "SWF tried to open a socket, but opening a socket is not allowed"
                    );

                    return;
                }
                (false, SocketMode::Ask) => {
                    let attempt_sandbox_connect = interface.confirm_socket(&host, port).await;

                    if !attempt_sandbox_connect {
                        // fail the connection.
                        let action = SocketAction::Connect(handle, ConnectionState::Failed);
                        let _ = send_action(&sender, action).await;
                        return;
                    }
                }
            }

            let timeout = async {
                Timer::after(timeout).await;
                Result::<(Box<dyn SocketStream>, Option<(SocketAddr, SocketAddr)>), ConnectError>::Err(
                    ConnectError::TimedOut,
                )
            };

            // NOTE: The timeout covers the TLS handshake of a secure socket too.
            let connect = async {
                let stream = TcpStream::connect((host.as_str(), port))
                    .await
                    .map_err(ConnectError::Io)?;

                // The local and remote addresses, for the address properties of `Socket`.
                let addresses = stream.local_addr().ok().zip(stream.peer_addr().ok());

                #[cfg(any(feature = "native-tls", feature = "rustls-tls"))]
                if secure {
                    return Ok((tls_handshake(&host, stream).await?, addresses));
                }
                Ok((Box::new(stream) as Box<dyn SocketStream>, addresses))
            };

            let stream = match connect.or(timeout).await {
                Ok((stream, addresses)) => {
                    if let Some((local, remote)) = addresses {
                        let action = SocketAction::Addresses(handle, local, remote);
                        if !send_action(&sender, action).await {
                            return;
                        }
                    }
                    let action = SocketAction::Connect(handle, ConnectionState::Connected);
                    if !send_action(&sender, action).await {
                        return;
                    }
                    stream
                }
                Err(ConnectError::TimedOut) => {
                    warn!("Connection to {}:{} timed out", host, port);
                    let action = SocketAction::Connect(handle, ConnectionState::TimedOut);
                    let _ = send_action(&sender, action).await;
                    return;
                }
                Err(ConnectError::Io(e)) if e.kind() == ErrorKind::TimedOut => {
                    warn!("Connection to {}:{} timed out", host, port);
                    let action = SocketAction::Connect(handle, ConnectionState::TimedOut);
                    let _ = send_action(&sender, action).await;
                    return;
                }
                Err(ConnectError::Io(err)) => {
                    warn!("Failed to connect to {}:{}, error: {}", host, port, err);
                    let action = SocketAction::Connect(handle, ConnectionState::Failed);
                    let _ = send_action(&sender, action).await;
                    return;
                }
                #[cfg(any(feature = "native-tls", feature = "rustls-tls"))]
                Err(ConnectError::Tls(err)) => {
                    warn!("TLS handshake with {}:{} failed: {}", host, port, err);
                    let action = SocketAction::Connect(handle, ConnectionState::InvalidCertificate);
                    let _ = send_action(&sender, action).await;
                    return;
                }
            };

            run_socket(stream, handle, receiver, sender).await;
        });

        tokio::spawn(future);
    }
}

/// Tries to send the given action properly handling failures.
///
/// Returns `true` when the action has been sent properly,
/// `false` when the channel is closed.
async fn send_action(sender: &Sender<SocketAction>, action: SocketAction) -> bool {
    sender
        .send(action)
        .await
        .inspect_err(|err| tracing::warn!("Failed to send SocketAction: {}", err))
        .is_ok()
}

/// Forwards data between a connected socket and the player until either end
/// closes the connection.
async fn run_socket(
    mut stream: Box<dyn SocketStream>,
    handle: SocketHandle,
    receiver: Receiver<Vec<u8>>,
    sender: Sender<SocketAction>,
) {
    //NOTE: We clone the sender here as we cant share it between async tasks.
    let sender2 = sender.clone();
    let (mut read, mut write) = tokio::io::split(&mut stream);

    let read = async move {
        loop {
            let mut buffer = [0; 4096];

            match read.read(&mut buffer).await {
                Err(e) if e.kind() == ErrorKind::TimedOut => {} // try again later.
                Err(_) | Ok(0) => {
                    let _ = send_action(&sender, SocketAction::Close(handle)).await;
                    break;
                }
                Ok(read) => {
                    let buffer = buffer.into_iter().take(read).collect::<Vec<_>>();

                    let action = SocketAction::Data(handle, buffer);
                    if !send_action(&sender, action).await {
                        return;
                    }
                }
            };
        }
    };

    let write = async move {
        let mut pending_write = vec![];

        loop {
            let close_connection = loop {
                match receiver.try_recv() {
                    Ok(val) => {
                        pending_write.extend(val);
                    }
                    Err(TryRecvError::Empty) => break false,
                    Err(TryRecvError::Closed) => {
                        //NOTE: Channel sender has been dropped.
                        //      This means we have to close the connection,
                        //      but not here, as we might have a pending write.
                        break true;
                    }
                }
            };

            if !pending_write.is_empty() {
                match write.write(&pending_write).await {
                    Err(e) if e.kind() == ErrorKind::TimedOut => {} // try again later.
                    Err(_) => {
                        let _ = send_action(&sender2, SocketAction::Close(handle)).await;
                        return;
                    }
                    Ok(written) => {
                        let _ = pending_write.drain(..written);
                    }
                }
            } else if close_connection {
                return;
            } else {
                // Receiver is empty and there's no pending data,
                // we may block here and wait for new data.
                match receiver.recv().await {
                    Ok(val) => {
                        pending_write.extend(val);
                    }
                    Err(_) => {
                        // Ignore the error here, it will be
                        // reported again in try_recv.
                    }
                }
            }
        }
    };

    //NOTE: If one future exits, this will take the other one down too.
    tokio::select! {
       _ = read => {},
       _ = write => {},
    }

    if let Err(e) = stream.shutdown().await {
        tracing::warn!("Failed to shutdown write half of TcpStream: {e}");
    }
}

/// Spawns a new asynchronous task in a tokio runtime, without the current executor needing to belong to tokio
pub async fn spawn_tokio<F>(future: F) -> F::Output
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let (sender, receiver) = tokio::sync::oneshot::channel();
    tokio::spawn(async move { sender.send(future.await) });
    tokio::task::unconstrained(receiver)
        .await
        .expect("Oneshot should succeed")
}

/// Forwards datagrams between a socket and the player until the player
/// drops either channel.
/// `deliver` returns `false` once the player stopped listening.
async fn forward_datagrams(
    socket: UdpSocket,
    outgoing: Receiver<(SocketAddr, Vec<u8>)>,
    mut deliver: impl FnMut(SocketAddr, Vec<u8>) -> bool,
) {
    let mut buffer = vec![0; 65536];
    loop {
        tokio::select! {
            received = socket.recv_from(&mut buffer) => {
                // An error here only concerns a single datagram (e.g. the remote
                // port was closed), not the socket.
                if let Ok((len, from)) = received
                    && !deliver(from, buffer[..len].to_vec())
                {
                    return;
                }
            }
            datagram = outgoing.recv() => {
                let Ok((to, data)) = datagram else {
                    // The sender was dropped, so the socket was closed.
                    return;
                };
                if let Err(err) = socket.send_to(&data, to).await {
                    tracing::debug!("Failed to send a datagram to {}: {}", to, err);
                }
            }
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used)]
mod tests {
    use ruffle_core::socket::SocketAction::{Close, Connect, Data};
    use std::net::SocketAddr;
    use std::str::FromStr;
    use tokio::net::TcpListener;
    use tokio::task;

    use crate::content::ContentDescriptor;

    use super::*;

    impl NavigatorInterface for () {
        fn navigate_to_website(&self, _url: Url) {}

        async fn open_file(&self, path: &Path) -> io::Result<File> {
            File::open(path)
        }

        async fn confirm_socket(&self, _host: &str, _port: u16) -> bool {
            true
        }
    }

    const TIMEOUT_ZERO: Duration = Duration::ZERO;
    // The timeout has to be large enough to allow "instantaneous" actions
    // and local IO to execute, but small enough to fail tests quickly.
    const TIMEOUT: Duration = Duration::from_secs(1);

    struct TestFutureSpawner;

    impl<E: 'static> FutureSpawner<E> for TestFutureSpawner {
        fn spawn(&self, future: OwnedFuture<(), E>) {
            task::spawn_local(future);
        }
    }

    macro_rules! async_timeout {
        () => {
            async {
                Timer::after(TIMEOUT).await;
                panic!("An action which should complete timed out")
            }
        };
    }

    macro_rules! async_test {
        (
            async fn $test_name:ident() $content:block
        ) => {
            #[tokio::test(flavor = "current_thread")]
            async fn $test_name() {
                task::LocalSet::new().run_until(async move $content).await;
            }
        }
    }

    macro_rules! dummy_handle {
        () => {
            SocketHandle::default()
        };
    }

    macro_rules! assert_next_socket_actions {
        ($receiver:expr;) => {
            // no more actions
        };
        ($receiver:expr; $action:expr, $($more:expr,)*) => {
            let action = loop {
                let action = $receiver.recv().or(async_timeout!()).await.expect("receive action");
                // The addresses of a connection aren't checked here.
                if !matches!(action, SocketAction::Addresses(..)) {
                    break action;
                }
            };
            assert_eq!(action, $action);
            assert_next_socket_actions!($receiver; $($more,)*);
        };
    }

    fn new_test_backend(socket_allow: bool) -> ExternalNavigatorBackend<TestFutureSpawner, ()> {
        let url = Url::parse("https://example.com/path/").unwrap();
        ExternalNavigatorBackend::new(
            url.clone(),
            None,
            None,
            TestFutureSpawner,
            None,
            false,
            Default::default(),
            if socket_allow {
                SocketMode::Allow
            } else {
                SocketMode::Deny
            },
            Rc::new(PlayingContent::DirectFile(ContentDescriptor {
                url,
                root_content_path: None,
            })),
            (),
        )
    }

    async fn start_test_server() -> (task::JoinHandle<TcpStream>, SocketAddr) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let accept_task = task::spawn_local(async move {
            let (socket, _) = listener.accept().or(async_timeout!()).await.unwrap();
            socket
        });
        (accept_task, addr)
    }

    fn connect_test_socket(
        addr: SocketAddr,
        timeout: Duration,
        socket_allow: bool,
    ) -> (Sender<Vec<u8>>, Receiver<SocketAction>) {
        let mut backend = new_test_backend(socket_allow);

        let (write, receiver) = async_channel::unbounded();
        let (sender, read) = async_channel::unbounded();

        backend.connect_socket(
            addr.ip().to_string(),
            addr.port(),
            timeout,
            false,
            dummy_handle!(),
            receiver,
            sender,
        );

        (write, read)
    }

    async fn write_server(server_socket: &mut TcpStream, data: &str) {
        server_socket
            .write(data.as_bytes())
            .or(async_timeout!())
            .await
            .expect("server write");
    }

    async fn read_server(server_socket: &mut TcpStream) -> String {
        let mut buffer = [0; 4096];

        let read = match server_socket.read(&mut buffer).await {
            Err(e) => panic!("server read error: {e}"),
            Ok(read) => read,
        };

        let buffer = buffer.into_iter().take(read).collect::<Vec<_>>();
        String::from_utf8(buffer).unwrap()
    }

    async fn write_client(client_write: &Sender<Vec<u8>>, data: &str) {
        client_write
            .send(data.as_bytes().to_vec())
            .or(async_timeout!())
            .await
            .expect("client write");
    }

    #[macro_rules_attribute::apply(async_test)]
    async fn test_socket_timeout() {
        let (_accept_task, addr) = start_test_server().await;
        let (_client_write, client_read) = connect_test_socket(addr, TIMEOUT_ZERO, true);
        assert_next_socket_actions!(
            client_read;
            Connect(dummy_handle!(), ConnectionState::TimedOut),
        );
    }

    #[macro_rules_attribute::apply(async_test)]
    async fn test_socket_connect() {
        let (accept_task, addr) = start_test_server().await;
        let (_client_write, client_read) = connect_test_socket(addr, TIMEOUT, true);
        let _server_socket = accept_task.await.unwrap();
        assert_next_socket_actions!(
            client_read;
            Connect(dummy_handle!(), ConnectionState::Connected),
        );
    }

    #[macro_rules_attribute::apply(async_test)]
    async fn test_socket_deny() {
        let (_accept_task, addr) = start_test_server().await;
        let (_client_write, client_read) = connect_test_socket(addr, TIMEOUT, false);

        assert_next_socket_actions!(
            client_read;
            Connect(dummy_handle!(), ConnectionState::Failed),
        );
    }

    #[macro_rules_attribute::apply(async_test)]
    async fn test_socket_fail() {
        // We want to use here an address that will cause the connection to fail instantly.
        // On Windows and macOS we use an IPv6 black hole address,
        // as connections to 127.0.0.42:226 do not fail instantly.
        // On Linux we try to use a loopback address with an unused port,
        // because some hosts try connecting to the black hole address.
        let addr = if cfg!(target_os = "linux") {
            SocketAddr::from_str("127.0.0.42:226")
        } else {
            SocketAddr::from_str("[100::]:42")
        }
        .expect("test address");
        let (_client_write, client_read) = connect_test_socket(addr, TIMEOUT, true);

        assert_next_socket_actions!(
            client_read;
            Connect(dummy_handle!(), ConnectionState::Failed),
        );
    }

    #[macro_rules_attribute::apply(async_test)]
    async fn test_socket_server_close() {
        let (accept_task, addr) = start_test_server().await;
        let (_client_write, client_read) = connect_test_socket(addr, TIMEOUT, true);

        let server_socket = accept_task.await.unwrap();
        assert_next_socket_actions!(
            client_read;
            Connect(dummy_handle!(), ConnectionState::Connected),
        );

        drop(server_socket);

        assert_next_socket_actions!(
            client_read;
            Close(dummy_handle!()),
        );
    }

    #[macro_rules_attribute::apply(async_test)]
    async fn test_socket_client_close() {
        let (accept_task, addr) = start_test_server().await;
        let (client_write, client_read) = connect_test_socket(addr, TIMEOUT, true);

        let mut server_socket = accept_task.await.unwrap();
        assert_next_socket_actions!(
            client_read;
            Connect(dummy_handle!(), ConnectionState::Connected),
        );

        drop(client_write);

        assert_eq!(read_server(&mut server_socket).await, "");
    }

    #[macro_rules_attribute::apply(async_test)]
    async fn test_socket_basic_communication() {
        let (accept_task, addr) = start_test_server().await;
        let (client_write, client_read) = connect_test_socket(addr, TIMEOUT, true);

        let mut server_socket = accept_task.await.unwrap();
        assert_next_socket_actions!(
            client_read;
            Connect(dummy_handle!(), ConnectionState::Connected),
        );

        write_server(&mut server_socket, "Hello World!").await;

        assert_next_socket_actions!(
            client_read;
            Data(dummy_handle!(), "Hello World!".as_bytes().to_vec()),
        );

        write_client(&client_write, "Hello from client").await;

        assert_eq!(read_server(&mut server_socket).await, "Hello from client");

        write_server(&mut server_socket, "from server 2").await;
        write_client(&client_write, "from client 2").await;

        assert_next_socket_actions!(
            client_read;
            Data(dummy_handle!(), "from server 2".as_bytes().to_vec()),
        );
        assert_eq!(read_server(&mut server_socket).await, "from client 2");
    }

    #[macro_rules_attribute::apply(async_test)]
    async fn test_socket_flush_before_close() {
        let (accept_task, addr) = start_test_server().await;
        let (client_write, client_read) = connect_test_socket(addr, TIMEOUT, true);

        let mut server_socket = accept_task.await.unwrap();
        assert_next_socket_actions!(
            client_read;
            Connect(dummy_handle!(), ConnectionState::Connected),
        );

        write_client(&client_write, "Sending some data").await;
        client_write.close();

        assert_eq!(read_server(&mut server_socket).await, "Sending some data");
    }
}
