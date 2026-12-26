//! Opt-in `OpenRGB` SDK server, protocol v0 to v6, on 127.0.0.1 only.
//!
//! The default mode is read-only. The virtual mode accepts colors for a wheel
//! that exists in memory only. The preview mode accepts one three-second preview
//! for the Haste 2 that was present at startup. Nothing is written to disk.

mod state;
#[cfg(test)]
mod tests;
mod wire;

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use openrustygb_protocol::{
    HEADER_LEN, SdkPacket, decode_sdk_packet, encode_sdk_packet, sdk_payload_len,
};
use openrustygb_transport_hid::HidInventory;

use super::{Haste2Mode, profiles, unique_haste2, write_haste2};
use state::{Access, Client, PREVIEW_WINDOW, Profiles, Server, lock};
use wire::MAX_KEPT_PAYLOAD;

/// Time between passive HID enumerations. One thread polls for all clients.
const POLL: Duration = Duration::from_secs(2);

/// What SDK clients may do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Mode {
    /// Lists a unique Haste 2 and refuses every change.
    Discovery,
    /// Lists a software wheel and never touches HID. Clients can read the names
    /// of saved color profiles and load them into that wheel.
    Virtual,
    /// Like `Discovery`, but accepts one preview within 30 seconds of startup.
    /// The caller must have asked the user for a reversible write.
    PreviewOnce,
}

#[derive(Clone, Copy, Debug)]
struct Limits {
    clients: usize,
    /// Time to finish a packet, to send the first one, or for one blocked write.
    /// A client that has sent a packet may then stay quiet, for example to wait
    /// for notifications.
    packet: Duration,
}

const LIMITS: Limits = Limits {
    clients: 16,
    packet: Duration::from_secs(5),
};

/// Serves SDK clients on 127.0.0.1 until the listener fails or the process ends.
/// Port 0 picks a free port. The bound address is printed.
pub(super) fn serve(port: u16, mode: Mode) -> io::Result<()> {
    let endpoint = if mode == Mode::Virtual {
        None
    } else {
        let inventory = HidInventory::enumerate().map_err(io::Error::other)?;
        match unique_haste2(&inventory, None) {
            Ok(endpoint) => Some(endpoint.clone()),
            Err(reason) if mode == Mode::PreviewOnce => {
                return Err(io::Error::new(io::ErrorKind::NotFound, reason));
            }
            Err(_) => None,
        }
    };
    let (access, notice) = access(mode);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    writeln!(
        io::stdout(),
        "OpenRGB SDK server listening on {}. {notice}",
        listener.local_addr()?
    )?;
    let server = Arc::new(Server::new(access, endpoint));
    if mode != Mode::Virtual {
        let server = Arc::clone(&server);
        thread::Builder::new()
            .name("sdk-inventory".into())
            .spawn(move || watch_inventory(&server))?;
    }
    accept_clients(&listener, &server, LIMITS)
}

/// The capability for `mode` and the text that tells the user about it.
fn access(mode: Mode) -> (Access, String) {
    match mode {
        Mode::Discovery => (
            Access::ReadOnly,
            "Read-only. Lighting writes are refused and reported colors are placeholders.".into(),
        ),
        Mode::Virtual => {
            let saved = match profiles::list() {
                Ok(names) => format!(
                    "Local SDK clients can see {} saved profile name(s).",
                    names.len()
                ),
                Err(error) => format!("Saved profiles are unavailable. {error}"),
            };
            (
                Access::Virtual(Profiles {
                    list: profiles::list,
                    load: profiles::load,
                }),
                format!("Virtual wheel only. No device is used. {saved}"),
            )
        }
        Mode::PreviewOnce => (
            Access::PreviewOnce(Box::new(|color, endpoint| {
                write_haste2(color, Haste2Mode::Preview, Some(endpoint))
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            })),
            format!(
                "The first valid color request within {} seconds starts one 3-second \
                 Haste 2 preview. Reported colors are placeholders.",
                PREVIEW_WINDOW.as_secs()
            ),
        ),
    }
}

/// Enumerates metadata while a client is connected or a preview is allowed. No
/// report is read or written. Runs until the process ends.
fn watch_inventory(server: &Server) {
    let mut failing = false;
    loop {
        server.wait_until_watched();
        let result = server.scan(HidInventory::enumerate);
        if let Err(error) = &result
            && !failing
        {
            log(&format!("SDK inventory unavailable: {error}"));
        }
        failing = result.is_err();
        thread::sleep(POLL);
    }
}

fn accept_clients(listener: &TcpListener, server: &Arc<Server>, limits: Limits) -> io::Result<()> {
    // Each client thread holds one clone, so the count drops even on a panic.
    let slots = Arc::new(());
    loop {
        let (stream, peer) = match listener.accept() {
            Ok(accepted) => accepted,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::Interrupted
                        | io::ErrorKind::ConnectionAborted
                        | io::ErrorKind::ConnectionReset
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error),
        };
        if !peer.ip().is_loopback() || Arc::strong_count(&slots) > limits.clients {
            continue;
        }
        let slot = Arc::clone(&slots);
        let server = Arc::clone(server);
        // A failed spawn drops the stream and the slot, which refuses the client.
        let _ = thread::Builder::new()
            .name("sdk-client".into())
            .spawn(move || {
                if let Err(error) = serve_client(&stream, &server, limits) {
                    log(&format!("SDK client disconnected: {error}"));
                }
                drop(slot);
            });
    }
}

/// Ends the notification thread on every exit path, even during a blocked write.
struct CloseOnDrop<'a>(&'a Client, &'a TcpStream);

impl Drop for CloseOnDrop<'_> {
    fn drop(&mut self) {
        self.0.close();
        let _ = self.1.shutdown(Shutdown::Both);
    }
}

fn serve_client(stream: &TcpStream, server: &Server, limits: Limits) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(limits.packet))?;
    let client = server.join();
    let writer = Mutex::new(stream);
    thread::scope(|scope| {
        let _closing = CloseOnDrop(&client, stream);
        thread::Builder::new()
            .name("sdk-notify".into())
            .spawn_scoped(scope, || {
                while client.wait() {
                    if exchange(server, &client, &writer, None).is_err() {
                        // The reader then ends the connection.
                        let _ = stream.shutdown(Shutdown::Both);
                        return;
                    }
                }
            })?;
        let mut idle = Some(limits.packet);
        while let Some(packet) = read_packet(stream, idle, limits.packet)? {
            idle = None;
            exchange(server, &client, &writer, Some(&packet))?;
        }
        Ok(())
    })
}

/// Answers `request`, if any, and then sends the notifications that are due.
///
/// The writer stays locked while the answer is built. A notification therefore
/// never overtakes an answer that predates the change it announces.
fn exchange(
    server: &Server,
    client: &Client,
    writer: &Mutex<&TcpStream>,
    request: Option<&SdkPacket>,
) -> io::Result<()> {
    let mut writer = lock(writer);
    let mut packets = request.map_or_else(Vec::new, |request| server.respond(client, request));
    packets.extend(server.notifications(client));
    let mut bytes = Vec::new();
    for packet in &packets {
        bytes.extend(encode_sdk_packet(packet).map_err(io::Error::other)?);
    }
    writer.write_all(&bytes)
}

/// Reads one packet, or `None` when the client closes between packets. Without
/// `idle` the first byte may take any time.
fn read_packet(
    stream: &TcpStream,
    idle: Option<Duration>,
    limit: Duration,
) -> io::Result<Option<SdkPacket>> {
    let mut bytes = vec![0; HEADER_LEN];
    let started = read_some(stream, &mut bytes, idle.map(|idle| Instant::now() + idle))?;
    if started == 0 {
        return Ok(None);
    }
    let deadline = Instant::now() + limit;
    read_all(stream, &mut bytes[started..], deadline)?;

    let size = sdk_payload_len(&bytes).map_err(invalid_data)?;
    let kept = size.min(MAX_KEPT_PAYLOAD);
    bytes.resize(HEADER_LEN + kept, 0);
    read_all(stream, &mut bytes[HEADER_LEN..], deadline)?;
    if size > kept {
        let mut discarded = [0; MAX_KEPT_PAYLOAD];
        let mut left = size - kept;
        while left > 0 {
            let chunk = left.min(discarded.len());
            read_all(stream, &mut discarded[..chunk], deadline)?;
            left -= chunk;
        }
        // The retained prefix is still too long for any request that is parsed.
        // Negotiation distinguishes a malformed nonempty body from an empty one.
        bytes[12..HEADER_LEN].copy_from_slice(&u32::try_from(kept).unwrap().to_le_bytes());
    }
    decode_sdk_packet(&bytes).map(Some).map_err(invalid_data)
}

fn read_all(stream: &TcpStream, mut buffer: &mut [u8], deadline: Instant) -> io::Result<()> {
    while !buffer.is_empty() {
        let count = read_some(stream, buffer, Some(deadline))?;
        if count == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buffer = &mut buffer[count..];
    }
    Ok(())
}

/// One read that cannot outlast `deadline`, however slowly bytes arrive.
fn read_some(
    mut stream: &TcpStream,
    buffer: &mut [u8],
    deadline: Option<Instant>,
) -> io::Result<usize> {
    loop {
        let left = deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()));
        if left.is_some_and(|left| left.is_zero()) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(left)?;
        match stream.read(buffer) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            result => return result,
        }
    }
}

fn invalid_data(error: openrustygb_protocol::SdkError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

/// Logging must not end a connection when the terminal is gone.
fn log(line: &str) {
    let _ = writeln!(io::stderr(), "{line}");
}
