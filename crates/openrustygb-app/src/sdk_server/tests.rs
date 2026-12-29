//! No test enumerates HID, opens a device or reads the user's profiles.

use std::io;
use std::net::SocketAddr;
use std::sync::mpsc;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::HidEndpointInfo;
use openrustygb_driver_hyperx_pulsefire_haste2::description as haste2_description;
use openrustygb_protocol::{
    CLIENT_NAME_PACKET, CONTROLLER_DATA_PACKET, MAX_PAYLOAD_LEN, client_name_packet,
    controller_data_request,
};

use super::state::logged_name;
use super::wire::{self, Status, ack, packet};
use super::*;

const TEST_LIMITS: Limits = Limits {
    clients: 2,
    packet: Duration::from_millis(300),
};
const COLOR: u32 = 0x0056_3412;
const PROFILE_COLOR: u32 = 0x0003_0201;

fn endpoint(serial: &str) -> HidEndpointInfo {
    HidEndpointInfo::new(
        Arc::from(&b"test-path"[..]),
        0x03F0,
        0x0B97,
        2,
        0xFF90,
        0xFF00,
        None,
        None,
        Some(Arc::from(serial)),
    )
}

fn discovery(connected: bool) -> Server {
    Server::new(Access::ReadOnly, connected.then(|| endpoint("first")))
}

fn virtual_wheel() -> Server {
    let profiles = Profiles {
        list: || Ok(vec!["Desk".into(), "Studio 夕".into()]),
        load: |name| match name {
            "Studio 夕" => Ok([1, 2, 3]),
            _ => Err("missing".into()),
        },
    };
    Server::new(Access::Virtual(profiles), None)
}

/// A preview server whose writer only records what it was asked to do.
fn preview(result: Result<(), String>) -> (Server, mpsc::Receiver<(Rgb8, HidEndpointInfo)>) {
    let (sender, calls) = mpsc::channel();
    let run = move |color, endpoint: &HidEndpointInfo| {
        sender.send((color, endpoint.clone())).unwrap();
        result.clone()
    };
    let server = Server::new(Access::PreviewOnce(Box::new(run)), Some(endpoint("first")));
    (server, calls)
}

fn scan(server: &Server, endpoints: &[HidEndpointInfo]) {
    server.scan(|| Ok::<_, ()>(endpoints.to_vec())).unwrap();
}

/// A client that supports controller updates but not profiles.
fn negotiated(server: &Server, version: u32) -> Arc<Client> {
    let client = server.join();
    server.respond(&client, &version_request(version));
    server.respond(&client, &flags_request(wire::SUPPORTS_CONTROLLERS));
    client
}

fn version_request(version: u32) -> SdkPacket {
    packet(0, wire::PROTOCOL, version.to_le_bytes().to_vec())
}

fn flags_request(flags: u32) -> SdkPacket {
    packet(0, wire::CLIENT_FLAGS, flags.to_le_bytes().to_vec())
}

fn count_request() -> SdkPacket {
    packet(0, wire::CONTROLLER_COUNT, Vec::new())
}

fn leds(id: u32, color: u32) -> SdkPacket {
    let payload = wire::sized_block(&wire::color_data(color));
    packet(id, wire::UPDATE_LEDS, payload)
}

fn zone(id: u32, color: u32) -> SdkPacket {
    let mut body = vec![0; 4];
    body.extend(wire::color_data(color));
    packet(id, wire::UPDATE_ZONE_LEDS, wire::sized_block(&body))
}

fn single(id: u32, color: u32) -> SdkPacket {
    let mut payload = vec![0; 4];
    payload.extend(color.to_le_bytes());
    packet(id, wire::UPDATE_SINGLE_LED, payload)
}

/// Status that a v6 client gets for `request`.
fn status(server: &Server, client: &Client, request: &SdkPacket) -> u32 {
    let replies = server.respond(client, request);
    let last = replies.last().unwrap();
    assert_eq!(
        (last.packet_id, last.device_id),
        (wire::ACK, request.device_id)
    );
    assert_eq!(last.payload[..4], request.packet_id.to_le_bytes());
    u32::from_le_bytes(last.payload[4..].try_into().unwrap())
}

fn listed_ids(server: &Server, client: &Client) -> Vec<u8> {
    server.respond(client, &count_request())[0].payload[4..].to_vec()
}

fn color_signal(id: u32, color: u32) -> SdkPacket {
    let mut payload = vec![14, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    payload.extend(color.to_le_bytes());
    packet(id, 1150, payload)
}

/// The server thread ends with the test process.
fn start(server: Server, limits: Limits) -> (SocketAddr, Arc<Server>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let server = Arc::new(server);
    let shared = Arc::clone(&server);
    thread::spawn(move || accept_clients(&listener, &shared, limits));
    (address, server)
}

fn connect(address: SocketAddr) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
}

fn send(stream: &mut TcpStream, packet: &SdkPacket) {
    stream
        .write_all(&encode_sdk_packet(packet).unwrap())
        .unwrap();
}

fn receive(stream: &mut TcpStream) -> SdkPacket {
    let mut bytes = vec![0; HEADER_LEN];
    stream.read_exact(&mut bytes).unwrap();
    let size = sdk_payload_len(&bytes).unwrap();
    bytes.resize(HEADER_LEN + size, 0);
    stream.read_exact(&mut bytes[HEADER_LEN..]).unwrap();
    decode_sdk_packet(&bytes).unwrap()
}

fn connect_v6(address: SocketAddr) -> TcpStream {
    let mut stream = connect(address);
    send(&mut stream, &version_request(6));
    for id in [wire::PROTOCOL, wire::SERVER_NAME, wire::ACK] {
        assert_eq!(receive(&mut stream).packet_id, id);
    }
    send(&mut stream, &flags_request(wire::SUPPORTS_CONTROLLERS));
    for id in [wire::SERVER_FLAGS, wire::ACK] {
        assert_eq!(receive(&mut stream).packet_id, id);
    }
    stream
}

/// A close with unread input can surface as a reset instead of EOF.
fn assert_closed(stream: &mut TcpStream) {
    match stream.read(&mut [0; 1]) {
        Ok(count) => assert_eq!(count, 0),
        Err(error) => assert!(
            matches!(
                error.kind(),
                io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
            ),
            "{error}"
        ),
    }
}

#[test]
fn listed_controllers_fit_the_one_led_layout() {
    let controller = haste2_description();
    assert_eq!(controller.modes.len(), 0);
    assert_eq!(controller.zone_names.len(), 1);
    assert_eq!(controller.led_names.len(), 1);
}

#[test]
fn controller_data_matches_the_pinned_v0_layout() {
    let mut body = b"\x06\0\0\0\x19\0HyperX Pulsefire Haste 2\0".to_vec();
    body.extend(b"\x1F\0HyperX Pulsefire Haste 2 Mouse\0");
    body.extend(b"\x01\0\0\x01\0\0\x01\0\0"); // version, serial, location
    body.extend([0; 6]); // no modes, active mode 0
    body.extend(b"\x01\0\x0D\0Scroll Wheel\0\0\0\0\0");
    body.extend(b"\x01\0\0\0\x01\0\0\0\x01\0\0\0\0\0");
    body.extend(b"\x01\0\x07\0Scroll\0\0\0\0\0");
    body.extend(b"\x01\0\x12\x34\x56\0");
    assert_eq!(
        wire::controller_data(&haste2_description(), COLOR, 1, 0),
        body
    );
}

#[test]
fn controller_data_matches_the_pinned_v6_layout() {
    let mut body = b"\x06\0\0\0\x19\0HyperX Pulsefire Haste 2\0\x07\0HyperX\0".to_vec();
    body.extend(b"\x1F\0HyperX Pulsefire Haste 2 Mouse\0");
    body.extend(b"\x01\0\0\x01\0\0\x01\0\0");
    body.extend([0; 6]);
    body.extend(b"\x01\0\x0D\0Scroll Wheel\0\0\0\0\0");
    body.extend(b"\x01\0\0\0\x01\0\0\0\x01\0\0\0\0\0");
    body.extend(b"\0\0\0\0\0\0\xFF\xFF\xFF\xFF\0\0\x01\0\0"); // segments to display name
    body.extend(b"\x01\0\x07\0Scroll\0");
    body.extend(b"\x01\0\x12\x34\x56\0");
    body.extend(b"\0\0\x05\0\0\0"); // LED display names, local and virtual flags
    body.extend(b"\x01\0\0\x01\0\0\0\0"); // display name, configuration
    assert_eq!(
        wire::controller_data(&haste2_description(), COLOR, 5, 6),
        body
    );
}

#[test]
fn each_protocol_adds_only_its_own_fields() {
    let sizes: Vec<_> = (0..=6)
        .map(|version| wire::controller_data(&haste2_description(), 0, 1, version).len())
        .collect();
    let v0 = sizes[0];
    // v1 vendor, v4 segment count, v5 flags and LED names, v6 the rest less the LED value.
    assert_eq!(
        sizes,
        [v0, v0 + 9, v0 + 9, v0 + 9, v0 + 11, v0 + 21, v0 + 34]
    );
}

#[test]
fn color_updates_match_the_pinned_layouts() {
    assert_eq!(leds(0, COLOR).payload, b"\x0A\0\0\0\x01\0\x12\x34\x56\0");
    assert_eq!(
        zone(0, COLOR).payload,
        b"\x0E\0\0\0\0\0\0\0\x01\0\x12\x34\x56\0"
    );
    assert_eq!(single(0, COLOR).payload, b"\0\0\0\0\x12\x34\x56\0");
    for request in [leds(0, COLOR), zone(0, COLOR), single(0, COLOR)] {
        assert_eq!(wire::color_update(&request), Ok(Some(COLOR)));
        // Every truncation fails, with or without a matching size field.
        for length in 0..request.payload.len() {
            let mut short = request.clone();
            short.payload.truncate(length);
            assert_eq!(wire::color_update(&short), Err(Status::InvalidData));
            if length >= 4 && request.packet_id != wire::UPDATE_SINGLE_LED {
                let size = u32::try_from(length).unwrap();
                short.payload[..4].copy_from_slice(&size.to_le_bytes());
                assert_eq!(wire::color_update(&short), Err(Status::InvalidData));
            }
        }
    }

    let sized = |id, body: &[u8]| wire::color_update(&packet(0, id, wire::sized_block(body)));
    assert_eq!(sized(wire::UPDATE_LEDS, &[0, 0]), Ok(None));
    assert_eq!(sized(wire::UPDATE_ZONE_LEDS, &[0; 6]), Ok(None));
    // Two colors, zone 1, zone -1.
    for (id, body) in [
        (wire::UPDATE_LEDS, &[2, 0, 1, 1, 1, 0, 2, 2, 2, 0][..]),
        (wire::UPDATE_ZONE_LEDS, &[1, 0, 0, 0, 1, 0, 1, 1, 1, 0]),
        (
            wire::UPDATE_ZONE_LEDS,
            &[255, 255, 255, 255, 1, 0, 1, 1, 1, 0],
        ),
    ] {
        assert_eq!(sized(id, body), Err(Status::InvalidData));
    }
    let mut wrong_led = single(0, COLOR);
    wrong_led.payload[0] = 1;
    assert_eq!(wire::color_update(&wrong_led), Err(Status::InvalidData));

    // A drained payload cannot pose as a complete one with a matching size.
    let mut body = wire::color_data(COLOR);
    body.resize(MAX_KEPT_PAYLOAD - 4, 0);
    assert_eq!(sized(wire::UPDATE_LEDS, &body), Err(Status::InvalidData));
}

#[test]
fn negotiation_is_capped_and_only_v6_gets_names_and_acks() {
    let server = discovery(false);
    let client = server.join();
    assert_eq!(
        server.respond(&client, &version_request(4)),
        [version_request(6)]
    );
    assert_eq!(server.respond(&client, &count_request()).len(), 1);

    let replies = server.respond(&client, &version_request(u32::MAX));
    assert_eq!(replies.len(), 3);
    assert_eq!(replies[0], version_request(6));
    assert_eq!(replies[1].packet_id, wire::SERVER_NAME);
    assert_eq!(replies[1].payload.last(), Some(&0));
    assert_eq!(replies[2], ack(0, wire::PROTOCOL, Status::Ok));
}

#[test]
fn a_missing_wheel_yields_no_controller() {
    let server = discovery(false);
    for version in [0, 6] {
        let client = negotiated(&server, version);
        let count = server.respond(&client, &count_request());
        assert_eq!(count[0].payload, [0; 4]);
        let data = server.respond(&client, &controller_data_request(0, Some(version)));
        let expected = (version == 6).then(|| ack(0, CONTROLLER_DATA_PACKET, Status::InvalidId));
        assert_eq!(data, Vec::from_iter(expected));
    }
}

#[test]
fn legacy_requests_choose_the_layout_and_v6_uses_the_negotiated_one() {
    let server = discovery(true);
    for (version, asked, layout) in [
        (0, None, 0),
        (4, Some(3), 3),
        (4, Some(99), 6),
        (6, Some(1), 6),
    ] {
        let client = negotiated(&server, version);
        let replies = server.respond(&client, &controller_data_request(0, asked));
        let data = wire::controller_data(&haste2_description(), 0, 1, layout);
        assert_eq!(replies[0].payload, wire::sized_block(&data));
    }
}

#[test]
fn discovery_refuses_every_change_and_reads_no_profiles() {
    let server = discovery(true);
    let v6 = negotiated(&server, 6);
    let v5 = negotiated(&server, 5);
    let changes = (1000..=1005)
        .chain(1050..=1052)
        .chain(1100..=1103)
        .chain([1130, 1131]);
    for id in changes {
        let request = packet(0, id, vec![0; 16]);
        assert_eq!(
            server.respond(&v6, &request),
            [ack(0, id, Status::NotAllowed)]
        );
        assert_eq!(server.respond(&v5, &request).len(), 0);
    }
    for request in [leds(0, COLOR), zone(0, COLOR), single(0, COLOR)] {
        assert_eq!(status(&server, &v6, &request), Status::NotAllowed as u32);
    }
    for id in [120, 140, 151, 152, 154, 156, 161, 201, 252, 303, 9999] {
        assert_eq!(
            server.respond(&v6, &packet(7, id, Vec::new())),
            [ack(7, id, Status::Unsupported)]
        );
    }
    assert_eq!(server.notifications(&v6).len(), 0);
}

#[test]
fn flags_never_grant_local_authority() {
    let asked = flags_request(1 << 16 | 0x1F);
    for (server, flags) in [(discovery(true), 1), (virtual_wheel(), 5)] {
        assert_eq!(
            server.respond(&negotiated(&server, 6), &asked),
            [
                packet(0, wire::SERVER_FLAGS, vec![flags, 0, 0, 0]),
                ack(0, wire::CLIENT_FLAGS, Status::Ok)
            ]
        );
        assert_eq!(server.respond(&negotiated(&server, 5), &asked).len(), 0);
    }
}

#[test]
fn client_names_stop_at_the_nul_and_are_bounded() {
    let server = discovery(false);
    let client = negotiated(&server, 6);
    assert_eq!(
        server.respond(&client, &packet(0, CLIENT_NAME_PACKET, Vec::new())),
        [ack(0, CLIENT_NAME_PACKET, Status::InvalidData)]
    );
    assert_eq!(logged_name(b"client\0rest"), "client");
    assert_eq!(logged_name(&[b'a'; 1000]).len(), 64);
}

#[test]
fn hotplug_keeps_an_id_while_connected_and_never_reuses_it() {
    let server = discovery(false);
    let v6 = negotiated(&server, 6);
    let v0 = server.join();
    let updated = [packet(0, wire::DEVICE_LIST_UPDATED, Vec::new())];

    scan(&server, &[]);
    assert_eq!(server.notifications(&v6).len(), 0);

    scan(&server, &[endpoint("first")]);
    assert_eq!(server.notifications(&v6), updated);
    assert_eq!(server.notifications(&v0), updated);
    assert_eq!(listed_ids(&server, &v6), [0; 4]);
    scan(&server, &[endpoint("first")]);
    assert_eq!(server.notifications(&v6).len(), 0);
    assert_eq!(listed_ids(&server, &v6), [0; 4]);

    // A swap between two scans is a different controller.
    scan(&server, &[endpoint("second")]);
    assert_eq!(server.notifications(&v6), updated);
    assert_eq!(listed_ids(&server, &v6), [1, 0, 0, 0]);
    let stale = controller_data_request(0, Some(6));
    assert_eq!(status(&server, &v6, &stale), Status::InvalidId as u32);

    // An ambiguous match, a failed scan and an unplug all withdraw the wheel.
    scan(&server, &[endpoint("first"), endpoint("second")]);
    assert_eq!(listed_ids(&server, &v6).len(), 0);
    scan(&server, &[endpoint("second")]);
    assert_eq!(listed_ids(&server, &v6), [2, 0, 0, 0]);
    assert!(server.scan(|| Err::<Vec<_>, _>("failed")).is_err());
    assert_eq!(listed_ids(&server, &v6).len(), 0);

    // Missed changes coalesce into one notification.
    assert_eq!(server.notifications(&v6), updated);
    assert_eq!(server.notifications(&v6).len(), 0);
}

#[test]
fn inventory_polling_sleeps_until_a_client_or_a_preview_needs_it() {
    let (server, _calls) = preview(Ok(()));
    server.wait_until_watched(); // Returns, because the preview can be revoked.

    let server = discovery(true);
    drop(server.join());
    let (sender, woken) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| {
            server.wait_until_watched();
            sender.send(()).unwrap();
        });
        let early = woken.recv_timeout(Duration::from_millis(100));
        let _client = server.join();
        let joined = woken.recv_timeout(Duration::from_secs(10));
        assert!(early.is_err());
        assert!(joined.is_ok());
    });
}

#[test]
fn clients_that_announce_no_support_get_no_color_signals() {
    let server = virtual_wheel();
    let client = server.join();
    server.respond(&client, &version_request(6));
    server.respond(&client, &leds(0, COLOR));
    assert_eq!(server.notifications(&client).len(), 0);
}

#[test]
fn virtual_colors_read_back_and_signal_every_v6_client() {
    let server = virtual_wheel();
    let writer = negotiated(&server, 6);
    let watcher = negotiated(&server, 6);
    let legacy = negotiated(&server, 4);
    for (color, request) in [
        (1, leds(0, 1)),
        (2, zone(0, 2)),
        // The unused high byte survives, as it does upstream.
        (0xFF00_0003, single(0, 0xFF00_0003)),
    ] {
        assert_eq!(status(&server, &writer, &request), 0);
        assert_eq!(server.notifications(&writer), [color_signal(0, color)]);
        assert_eq!(server.notifications(&watcher), [color_signal(0, color)]);
        assert_eq!(server.notifications(&legacy).len(), 0);
    }
    let data = server.respond(&legacy, &controller_data_request(0, Some(4)));
    assert!(data[0].payload.ends_with(b"\x01\0\x03\0\0\xFF"));
    assert!(
        data[0]
            .payload
            .windows(13)
            .any(|text| text == b"Virtual Wheel")
    );

    assert_eq!(server.respond(&legacy, &leds(0, COLOR)).len(), 0);
    assert_eq!(server.notifications(&watcher), [color_signal(0, COLOR)]);
    // Several updates before delivery become one with the latest color.
    server.respond(&writer, &leds(0, 7));
    server.respond(&writer, &leds(0, 8));
    assert_eq!(server.notifications(&watcher), [color_signal(0, 8)]);
}

#[test]
fn virtual_errors_follow_the_pinned_order_and_change_nothing() {
    let server = virtual_wheel();
    let client = negotiated(&server, 6);
    let mut long_single = single(9, COLOR);
    long_single.payload.push(0);
    let mut wrong_size = leds(0, COLOR);
    wrong_size.payload.push(0);
    for (request, expected) in [
        (packet(9, wire::UPDATE_LEDS, vec![]), Status::InvalidData),
        (packet(9, wire::UPDATE_LEDS, vec![0]), Status::InvalidId),
        (long_single, Status::InvalidData),
        (leds(9, COLOR), Status::InvalidId),
        (zone(9, COLOR), Status::InvalidId),
        (single(9, COLOR), Status::InvalidId),
        (wrong_size, Status::InvalidData),
        (packet(9, wire::SET_CUSTOM_MODE, vec![]), Status::InvalidId),
        (packet(9, wire::UPDATE_MODE, vec![0]), Status::InvalidId),
        (
            packet(0, wire::UPDATE_MODE, vec![0; 64]),
            Status::InvalidData,
        ),
        (packet(0, 1102, vec![0; 64]), Status::NotAllowed),
        (packet(0, 1000, vec![0; 8]), Status::NotAllowed),
    ] {
        assert_eq!(status(&server, &client, &request), expected as u32);
    }
    // Upstream accepts this without a signal when there is no mode to select.
    let custom = packet(0, wire::SET_CUSTOM_MODE, Vec::new());
    assert_eq!(status(&server, &client, &custom), 0);
    assert_eq!(server.notifications(&client).len(), 0);
}

#[test]
fn virtual_profiles_load_colors_but_are_never_written() {
    let server = virtual_wheel();
    let client = negotiated(&server, 6);
    let watcher = negotiated(&server, 6);
    let both = wire::SUPPORTS_CONTROLLERS | wire::SUPPORTS_PROFILES;
    server.respond(&client, &flags_request(both));

    let list = server.respond(&client, &packet(0, wire::PROFILE_LIST, Vec::new()));
    assert_eq!(
        list[0].payload,
        "\x1A\0\0\0\x02\0\x05\0Desk\0\x0B\0Studio 夕\0".as_bytes()
    );

    let load = |name: &str| packet(0, wire::LOAD_PROFILE, name.as_bytes().to_vec());
    for name in ["", "missing\0", "Studio 夕\0Desk\0"] {
        assert_eq!(
            status(&server, &client, &load(name)),
            Status::InvalidData as u32
        );
    }
    let invalid_utf8 = packet(0, wire::LOAD_PROFILE, vec![0xFF, 0]);
    assert_eq!(
        status(&server, &client, &invalid_utf8),
        Status::InvalidData as u32
    );
    assert_eq!(server.notifications(&client).len(), 0);

    assert_eq!(status(&server, &client, &load("Studio 夕\0")), 0);
    let changed = |name: &str| packet(0, 157, wire::c_string(name));
    assert_eq!(
        server.notifications(&client),
        [color_signal(0, PROFILE_COLOR), changed("Studio 夕")]
    );
    // This client did not ask for profile notifications.
    assert_eq!(
        server.notifications(&watcher),
        [color_signal(0, PROFILE_COLOR)]
    );
    let active = packet(0, wire::ACTIVE_PROFILE, Vec::new());
    assert_eq!(
        server.respond(&client, &active)[0].payload,
        "Studio 夕\0".as_bytes()
    );
    let clear = packet(0, wire::CLEAR_ACTIVE_PROFILE, Vec::new());
    assert_eq!(status(&server, &client, &clear), 0);
    assert_eq!(server.notifications(&client), [changed("")]);

    for id in [
        wire::SAVE_PROFILE,
        wire::DELETE_PROFILE,
        wire::UPLOAD_PROFILE,
    ] {
        let request = packet(0, id, b"Desk\0".to_vec());
        assert_eq!(
            status(&server, &client, &request),
            Status::NotAllowed as u32
        );
    }
}

#[test]
fn an_unreadable_profile_folder_still_answers_with_an_empty_list() {
    let profiles = Profiles {
        list: || Err("denied".into()),
        load: |_| Err("denied".into()),
    };
    let server = Server::new(Access::Virtual(profiles), None);
    let replies = server.respond(
        &negotiated(&server, 6),
        &packet(0, wire::PROFILE_LIST, Vec::new()),
    );
    assert_eq!(replies[0].payload, [6, 0, 0, 0, 0, 0]);
    assert_eq!(replies[1], ack(0, wire::PROFILE_LIST, Status::Generic));
}

#[test]
fn one_valid_command_uses_the_physical_preview_for_all_clients() {
    for request in [leds(0, COLOR), zone(0, COLOR), single(0, COLOR)] {
        let (server, calls) = preview(Ok(()));
        let client = negotiated(&server, 6);
        // None of these name a color for the listed wheel.
        for refused in [
            leds(1, COLOR),
            packet(0, wire::UPDATE_LEDS, wire::sized_block(&[0, 0])),
            packet(0, wire::UPDATE_LEDS, vec![1; 10]),
            packet(0, wire::SET_CUSTOM_MODE, Vec::new()),
            packet(0, 1102, vec![0; 16]),
        ] {
            assert_ne!(status(&server, &client, &refused), 0);
        }
        assert!(calls.try_recv().is_err());

        assert_eq!(status(&server, &client, &request), 0);
        assert_eq!(
            calls.try_recv(),
            Ok((Rgb8::new(0x12, 0x34, 0x56), endpoint("first")))
        );
        for client in [client, negotiated(&server, 6)] {
            assert_eq!(
                status(&server, &client, &request),
                Status::NotAllowed as u32
            );
            // The color is not retained by the device, so none is reported.
            assert_eq!(server.notifications(&client).len(), 0);
        }
        assert!(calls.try_recv().is_err());
    }
}

#[test]
fn a_failed_preview_is_reported_and_not_retried() {
    let (server, calls) = preview(Err("unplugged".into()));
    let client = negotiated(&server, 6);
    let request = leds(0, COLOR);
    assert_eq!(status(&server, &client, &request), Status::Generic as u32);
    assert_eq!(
        status(&server, &client, &request),
        Status::NotAllowed as u32
    );
    assert_eq!(calls.try_iter().count(), 1);
}

#[test]
fn the_preview_permission_expires() {
    let (server, calls) = preview(Ok(()));
    assert!(server.preview_allowed());
    server.expire_preview();
    assert!(!server.preview_allowed());
    let client = negotiated(&server, 6);
    assert_eq!(
        status(&server, &client, &leds(0, COLOR)),
        Status::NotAllowed as u32
    );
    assert!(calls.try_recv().is_err());
}

#[test]
fn a_reconnected_or_replaced_wheel_never_regains_the_preview() {
    for interruption in [vec![], vec![endpoint("second")]] {
        let (server, calls) = preview(Ok(()));
        let v6 = negotiated(&server, 6);
        let v5 = negotiated(&server, 5);
        scan(&server, &interruption);
        server.respond(&v5, &leds(0, COLOR));
        scan(&server, &[endpoint("first")]);
        let id = u32::from_le_bytes(listed_ids(&server, &v6).try_into().unwrap());
        assert_ne!(id, 0);
        assert_eq!(
            status(&server, &v6, &leds(0, COLOR)),
            Status::InvalidId as u32
        );
        assert_eq!(
            status(&server, &v6, &leds(id, COLOR)),
            Status::NotAllowed as u32
        );
        // An index still selects the wheel for older clients, but grants nothing.
        server.respond(&v5, &leds(0, COLOR));
        assert!(calls.try_recv().is_err());
    }
}

#[test]
fn racing_clients_start_one_preview() {
    let (server, calls) = preview(Ok(()));
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| server.respond(&negotiated(&server, 6), &leds(0, COLOR)));
        }
    });
    assert_eq!(calls.try_iter().count(), 1);
}

#[test]
fn a_v6_client_discovers_the_wheel_and_later_changes_over_loopback() {
    let (address, server) = start(discovery(true), TEST_LIMITS);
    assert!(address.ip().is_loopback());
    let mut stream = connect_v6(address);
    send(&mut stream, &client_name_packet("loopback test").unwrap());
    assert_eq!(receive(&mut stream), ack(0, CLIENT_NAME_PACKET, Status::Ok));

    // Longer than the packet limit: a quiet client stays connected.
    thread::sleep(TEST_LIMITS.packet * 2);
    send(&mut stream, &count_request());
    assert_eq!(receive(&mut stream).payload, [1, 0, 0, 0, 0, 0, 0, 0]);
    receive(&mut stream);
    send(&mut stream, &controller_data_request(0, Some(6)));
    let data = wire::controller_data(&haste2_description(), 0, 1, 6);
    assert_eq!(receive(&mut stream).payload, wire::sized_block(&data));
    receive(&mut stream);

    // Notifications arrive without a request.
    for endpoints in [vec![], vec![endpoint("first")]] {
        scan(&server, &endpoints);
        assert_eq!(
            receive(&mut stream),
            packet(0, wire::DEVICE_LIST_UPDATED, Vec::new())
        );
    }
    send(&mut stream, &count_request());
    assert_eq!(receive(&mut stream).payload, [1, 0, 0, 0, 1, 0, 0, 0]);
}

#[test]
fn a_virtual_write_reaches_both_clients_over_loopback() {
    let (address, _server) = start(virtual_wheel(), TEST_LIMITS);
    let mut writer = connect_v6(address);
    let mut watcher = connect_v6(address);
    send(&mut writer, &leds(0, COLOR));
    assert_eq!(receive(&mut watcher), color_signal(0, COLOR));
    // The acknowledgement and the signal leave together, in this order.
    assert_eq!(receive(&mut writer), ack(0, wire::UPDATE_LEDS, Status::Ok));
    assert_eq!(receive(&mut writer), color_signal(0, COLOR));
}

#[test]
fn a_stalled_client_does_not_delay_the_others() {
    let (address, _server) = start(virtual_wheel(), TEST_LIMITS);
    let _stalled = connect_v6(address);
    let mut writer = connect_v6(address);
    for color in 0..5000 {
        send(&mut writer, &leds(0, color));
        assert_eq!(receive(&mut writer).packet_id, wire::ACK);
        assert_eq!(receive(&mut writer), color_signal(0, color));
    }
}

#[test]
fn a_v4_client_gets_empty_profile_and_plugin_lists() {
    let (address, _server) = start(discovery(false), TEST_LIMITS);
    let mut stream = connect(address);
    send(&mut stream, &version_request(4));
    receive(&mut stream);
    for id in [wire::PROFILE_LIST, wire::PLUGIN_LIST] {
        send(&mut stream, &packet(0, id, Vec::new()));
        assert_eq!(receive(&mut stream), packet(0, id, vec![6, 0, 0, 0, 0, 0]));
    }
}

#[test]
fn large_payloads_preserve_negotiation_semantics_and_frame_alignment() {
    let limits = Limits {
        packet: Duration::from_secs(10),
        ..TEST_LIMITS
    };
    let (address, _server) = start(discovery(false), limits);
    let mut stream = connect_v6(address);
    // A nonempty request with a bad length resets the session to v0.
    send(
        &mut stream,
        &packet(0, wire::PROTOCOL, vec![0; MAX_KEPT_PAYLOAD + 1]),
    );
    assert_eq!(receive(&mut stream).packet_id, wire::PROTOCOL);
    send(
        &mut stream,
        &packet(0, wire::UPDATE_LEDS, vec![0xA5; MAX_PAYLOAD_LEN]),
    );
    send(&mut stream, &count_request());
    assert_eq!(
        receive(&mut stream),
        packet(0, wire::CONTROLLER_COUNT, vec![0; 4])
    );
}

#[test]
fn malformed_headers_close_the_connection() {
    let (address, _server) = start(discovery(false), TEST_LIMITS);
    let mut oversized = b"ORGB\0\0\0\0\0\0\0\0".to_vec();
    oversized.extend(u32::MAX.to_le_bytes());
    for header in [b"GET / HTTP/1.1\r\n".to_vec(), oversized] {
        let mut stream = connect(address);
        stream.write_all(&header).unwrap();
        assert_closed(&mut stream);
    }
}

#[test]
fn silent_and_trickling_clients_are_timed_out() {
    let (address, _server) = start(discovery(false), TEST_LIMITS);
    let mut silent = connect(address);
    let mut trickling = connect(address);
    let began = Instant::now();
    // Every byte arrives within the limit, but the packet as a whole does not.
    for byte in b"ORGB\0\0\0\0\0\0\0\0" {
        if trickling.write_all(&[*byte]).is_err() {
            break;
        }
        thread::sleep(TEST_LIMITS.packet / 4);
    }
    assert_closed(&mut trickling);
    assert_closed(&mut silent);
    assert!(began.elapsed() < Duration::from_secs(8));
}

#[test]
fn clients_over_the_limit_are_refused_until_a_slot_is_free() {
    // The timeout exceeds the client read timeout, so only the limit can close it.
    let limits = Limits {
        packet: Duration::from_secs(60),
        ..TEST_LIMITS
    };
    let (address, _server) = start(discovery(false), limits);
    let count = count_request();
    let mut held: Vec<_> = (0..TEST_LIMITS.clients)
        .map(|_| {
            let mut stream = connect(address);
            send(&mut stream, &count);
            receive(&mut stream);
            stream
        })
        .collect();
    assert_closed(&mut connect(address));

    held.pop();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let mut stream = connect(address);
        let bytes = encode_sdk_packet(&count).unwrap();
        let served = stream.write_all(&bytes).is_ok() && matches!(stream.read(&mut [0; 1]), Ok(1));
        if served {
            break;
        }
        assert!(Instant::now() < deadline, "slot was not released");
        thread::sleep(Duration::from_millis(20));
    }
}
