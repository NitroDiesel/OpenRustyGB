use super::*;
use std::collections::VecDeque;
use std::io;
use std::sync::Arc;

/// Settings bytes 2 to 17. The layer byte has only the backlight layer set,
/// plus unrelated high bits that every change must keep.
const STORED: [u8; 16] = [0x0F, 1, 100, 3, 4, 5, 0xF1, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Simulated keyboard. It answers settings requests and records decoded packets.
#[derive(Default)]
struct FakeKeyboard {
    sent: Vec<Packet>,
    queue: VecDeque<Vec<u8>>,
    lost_requests: usize,
    silent: bool,
    confirm_save: bool,
    fail_at: Option<usize>,
    short: bool,
}

fn reply(fields: &[(usize, u8)]) -> Vec<u8> {
    let mut packet = [0; PACKET_LEN];
    for (index, value) in fields {
        packet[*index] = *value;
    }
    let mut report = vec![REPORT_ID];
    report.extend(
        packet
            .iter()
            .zip(REPLY_MASK)
            .map(|(value, mask)| value ^ mask),
    );
    report
}

fn chunk_reply(chunk: u8) -> Vec<u8> {
    let start = usize::from(chunk - 1) * REPLY_DATA_LEN;
    let mut fields = vec![
        (REPLY_BLOCK, READ_BLOCK_SETTINGS),
        (3, 2),
        (REPLY_CHUNK, chunk),
    ];
    fields.extend(
        STORED[start..]
            .iter()
            .take(REPLY_DATA_LEN)
            .enumerate()
            .map(|(index, value)| (REPLY_DATA + index, *value)),
    );
    reply(&fields)
}

impl OutputWriter<REPORT_LEN> for FakeKeyboard {
    type Error = io::Error;

    fn write_output(&mut self, report: &OutputReport<REPORT_LEN>) -> Result<usize, io::Error> {
        if self.fail_at == Some(self.sent.len()) {
            self.fail_at = None;
            return Err(io::Error::other("unplugged"));
        }
        let bytes = report.as_bytes();
        assert_eq!(bytes[0], REPORT_ID);
        let packet: Packet = std::array::from_fn(|index| bytes[index + 1] ^ SEND_MASK[index]);
        self.sent.push(packet);
        if packet[..3] == *READ_REQUEST {
            if self.lost_requests > 0 {
                self.lost_requests -= 1;
            } else if !self.silent {
                self.queue.push_back(chunk_reply(1));
                self.queue.push_back(vec![0x01, 0x02]); // unrelated report
                self.queue.push_back(chunk_reply(2));
            }
        }
        if packet[1] == COMMAND_SAVE && self.confirm_save {
            self.queue.push_back(vec![0x01, 0x02]);
            self.queue
                .push_back(reply(&[(0, HEADER), (1, REPLY_SAVE_DONE)]));
        }
        Ok(REPORT_LEN - usize::from(self.short))
    }
}

impl TimedInputReader<REPORT_LEN> for FakeKeyboard {
    type Error = io::Error;

    fn read_input_timeout(
        &mut self,
        report: &mut [u8; REPORT_LEN],
        _timeout_ms: i32,
    ) -> Result<usize, io::Error> {
        let Some(next) = self.queue.pop_front() else {
            return Ok(0);
        };
        report[..next.len()].copy_from_slice(&next);
        Ok(next.len())
    }
}

/// The settings packet built from `STORED` with some bytes replaced.
fn settings(changes: &[(usize, u8)]) -> Packet {
    let mut packet = [0; PACKET_LEN];
    packet[..2].copy_from_slice(&[HEADER, COMMAND_SETTINGS]);
    packet[SETTINGS_DATA].copy_from_slice(&STORED);
    for (index, value) in changes {
        packet[*index] = *value;
    }
    packet
}

const READ_REQUEST: &[u8] = &[0x08, 0x00, 0x01];
const ACK: &[u8] = &[0x04];

/// Checks the settings read that starts every change and returns the rest.
fn after_settings_read(keyboard: &FakeKeyboard) -> &[Packet] {
    let read = [packet(READ_REQUEST), packet(ACK), packet(ACK)];
    assert_eq!(keyboard.sent[..3], read);
    &keyboard.sent[3..]
}

#[test]
fn matcher_uses_the_interface_and_ignores_usage() {
    let endpoint = |vid, pid, interface, usage| {
        HidEndpointInfo::new(
            Arc::from(&b"m1"[..]),
            vid,
            pid,
            interface,
            0xFF00,
            usage,
            None,
            None,
            None,
        )
    };
    assert!(matches(&endpoint(0x31D6, 0x006E, 2, 1)));
    assert!(matches(&endpoint(0x31D6, 0x006E, 2, 9)));
    assert!(!matches(&endpoint(0x31D6, 0x006E, 1, 1)));
    assert!(!matches(&endpoint(0x31D6, 0x006F, 2, 1)));
    assert!(!matches(&endpoint(0x31D7, 0x006E, 2, 1)));
}

#[test]
fn reports_are_masked_on_the_wire() {
    assert_eq!(
        encode(&packet(READ_REQUEST)).as_bytes(),
        &[
            0x04, 0x86, 0x96, 0xCF, 0x6A, 0xF2, 0x72, 0x99, 0x48, 0x58, 0x61, 0x27, 0x58, 0xE8,
            0x9A, 0x7F, 0x01, 0x95, 0xEE, 0xED, 0x2F
        ]
    );
}

#[test]
fn direct_device_mode_updates_settings_keys_and_underglow() {
    let mut keys = [Rgb8::BLACK; KEY_COUNT];
    keys[1] = Rgb8::new(1, 2, 3);
    let mut keyboard = MarsbackM1::new(FakeKeyboard::default());
    keyboard
        .set_device(
            &Backlight::Direct {
                keys: &keys,
                brightness: 200,
            },
            &Underglow::Direct {
                color: Rgb8::new(4, 5, 6),
                brightness: 128,
            },
        )
        .unwrap();
    let sent = after_settings_read(&keyboard.io);
    assert_eq!(sent[0], settings(&[(4, 200), (6, 2), (8, 0xFA)]));
    assert_eq!(sent.len(), 1 + KEY_COUNT + 1);
    // LED 1 is F1 at row 0, column 1.
    assert_eq!(sent[2], packet(&[8, 8, 1, 0, 1, 1, 1, 1, 2, 3]));
    assert_eq!(
        sent[KEY_COUNT + 1],
        packet(&[8, 0x0B, 0, 7, 0, 0, 0, 0, 0, 4, 5, 6])
    );
}

#[test]
fn device_mode_enables_effect_layers_without_resending_effects() {
    let backlight = Effect::new(Zone::Backlight, "Wind", Some(8_000), None).unwrap();
    let mut keyboard = MarsbackM1::new(FakeKeyboard::default());
    keyboard
        .set_device(
            &Backlight::Effect {
                effect: backlight,
                brightness: 50,
            },
            &Underglow::Off,
        )
        .unwrap();
    // Off keeps the stored underglow brightness divider.
    assert_eq!(after_settings_read(&keyboard.io), [settings(&[(4, 50)])]);
}

#[test]
fn unchanged_keys_and_settings_are_not_rewritten() {
    let mut keys = [Rgb8::BLACK; KEY_COUNT];
    let mut keyboard = MarsbackM1::new(FakeKeyboard::default());
    keyboard.update_keys(&keys).unwrap();
    assert_eq!(keyboard.io.sent.len(), KEY_COUNT);
    keys[5] = Rgb8::new(1, 1, 1);
    keyboard.update_keys(&keys).unwrap();
    assert_eq!(keyboard.io.sent.len(), KEY_COUNT + 1);

    // The stored settings already have this layer and brightness.
    let mut keyboard = MarsbackM1::new(FakeKeyboard::default());
    let effect = Effect::new(Zone::Backlight, "wind", Some(4_500), None).unwrap();
    keyboard
        .set_backlight(&Backlight::Effect {
            effect,
            brightness: 100,
        })
        .unwrap();
    assert_eq!(
        after_settings_read(&keyboard.io),
        [packet(&[8, 5, 9, 0x94, 0x11])]
    );
}

#[test]
fn failed_keys_are_sent_again() {
    let keys = [Rgb8::BLACK; KEY_COUNT];
    let mut keyboard = MarsbackM1::new(FakeKeyboard {
        fail_at: Some(3),
        ..FakeKeyboard::default()
    });
    assert!(matches!(
        keyboard.update_keys(&keys),
        Err(M1Error::Write(ExactWriteError::Transport(_)))
    ));
    assert_eq!(keyboard.io.sent.len(), 3);
    keyboard.update_keys(&keys).unwrap();
    assert_eq!(keyboard.io.sent.len(), KEY_COUNT);
}

#[test]
fn backlight_effect_changes_only_its_layers_and_brightness() {
    let mut keyboard = MarsbackM1::new(FakeKeyboard::default());
    let effect = Effect::new(
        Zone::Backlight,
        "Breathing",
        Some(10_000),
        Some(Rgb8::new(9, 8, 7)),
    )
    .unwrap();
    keyboard
        .set_backlight(&Backlight::Effect {
            effect,
            brightness: 255,
        })
        .unwrap();
    assert_eq!(
        after_settings_read(&keyboard.io),
        [
            settings(&[(4, 255)]),
            packet(&[8, 5, 3, 0x10, 0x27, 0, 0, 1, 9, 8, 7])
        ]
    );
}

#[test]
fn underglow_modes_leave_the_backlight_alone() {
    let mut keyboard = MarsbackM1::new(FakeKeyboard::default());
    let effect = Effect::new(Zone::Underglow, "Gradient", Some(500), None).unwrap();
    keyboard
        .set_underglow(&Underglow::Effect {
            effect,
            brightness: 255,
        })
        .unwrap();
    assert_eq!(
        after_settings_read(&keyboard.io),
        [
            settings(&[(6, 1), (8, 0xF9)]),
            packet(&[8, 0x0B, 0, 4, 0xF4, 0x01])
        ]
    );

    // The underglow layer is already off in the stored settings.
    let mut keyboard = MarsbackM1::new(FakeKeyboard::default());
    keyboard.set_underglow(&Underglow::Off).unwrap();
    assert_eq!(after_settings_read(&keyboard.io).len(), 0);
}

#[test]
fn underglow_brightness_becomes_the_nearest_divider() {
    for (brightness, divider) in [(0, 0), (1, 255), (64, 4), (128, 2), (170, 2), (255, 1)] {
        assert_eq!(underglow_divider(brightness), divider);
    }
}

#[test]
fn settings_reads_retry_once_and_ignore_stale_reports() {
    let mut keyboard = MarsbackM1::new(FakeKeyboard {
        queue: [chunk_reply(2), chunk_reply(1)].into(),
        lost_requests: 1,
        ..FakeKeyboard::default()
    });
    assert_eq!(keyboard.settings().unwrap(), settings(&[]));
    assert_eq!(
        keyboard.io.sent,
        [
            packet(READ_REQUEST),
            packet(READ_REQUEST),
            packet(ACK),
            packet(ACK)
        ]
    );
}

#[test]
fn unreadable_settings_prevent_every_change() {
    let mut keyboard = MarsbackM1::new(FakeKeyboard {
        silent: true,
        ..FakeKeyboard::default()
    });
    let keys = [Rgb8::BLACK; KEY_COUNT];
    let direct = Backlight::Direct {
        keys: &keys,
        brightness: 1,
    };
    assert!(matches!(
        keyboard.set_backlight(&direct),
        Err(M1Error::SettingsUnavailable)
    ));
    assert!(matches!(keyboard.save(), Err(M1Error::SettingsUnavailable)));
    assert_eq!(keyboard.io.sent, [packet(READ_REQUEST); 4]);
}

#[test]
fn save_reuses_current_settings_and_needs_confirmation() {
    let mut keyboard = MarsbackM1::new(FakeKeyboard {
        confirm_save: true,
        ..FakeKeyboard::default()
    });
    keyboard.save().unwrap();
    assert_eq!(after_settings_read(&keyboard.io), [settings(&[(1, 0xF2)])]);

    let mut keyboard = MarsbackM1::new(FakeKeyboard::default());
    assert!(matches!(keyboard.save(), Err(M1Error::SaveUnconfirmed)));
}

#[test]
fn short_writes_are_rejected() {
    let mut keyboard = MarsbackM1::new(FakeKeyboard {
        short: true,
        ..FakeKeyboard::default()
    });
    assert!(matches!(
        keyboard.update_underglow(Rgb8::BLACK),
        Err(M1Error::Write(ExactWriteError::ShortWrite { .. }))
    ));
}

#[test]
fn effects_reject_invalid_parameters_and_zones() {
    let color = Some(Rgb8::BLACK);
    let new = Effect::new;
    assert_eq!(
        new(Zone::Underglow, "Wind", Some(5_000), None),
        Err(InvalidEffect::UnknownName)
    );
    assert_eq!(
        new(Zone::Backlight, "Static", Some(1), color),
        Err(InvalidEffect::SpeedNotSupported)
    );
    assert_eq!(
        new(Zone::Backlight, "Static", None, None),
        Err(InvalidEffect::ColorRequired)
    );
    assert_eq!(
        new(Zone::Backlight, "Star", Some(4_000), color),
        Err(InvalidEffect::ColorNotSupported)
    );
    for speed in [None, Some(2_999), Some(5_001)] {
        assert_eq!(
            new(Zone::Backlight, "Star", speed, None),
            Err(InvalidEffect::Speed {
                slowest: 5_000,
                fastest: 3_000
            })
        );
    }

    let effect = new(Zone::Backlight, "Star", Some(4_000), None).unwrap();
    let mut keyboard = MarsbackM1::new(FakeKeyboard::default());
    assert!(matches!(
        keyboard.set_underglow(&Underglow::Effect {
            effect,
            brightness: 1
        }),
        Err(M1Error::WrongZone)
    ));
    assert_eq!(keyboard.io.sent.len(), 0);
}

#[test]
fn descriptions_keep_upstream_zone_modes() {
    let device = description();
    assert_eq!(device.led_names.len(), LED_COUNT);
    assert_eq!(device.led_names[LED_COUNT - 1], "Underglow");
    assert_eq!(device.modes.len(), 1);
    assert_eq!(zone_modes(Zone::Backlight).len(), 9);
    let underglow = zone_modes(Zone::Underglow);
    assert_eq!(underglow.len(), 7);
    assert_eq!(
        (underglow[5].name.as_str(), underglow[5].value),
        ("Blink", 8)
    );
    assert_eq!(
        (underglow[6].name.as_str(), underglow[6].value),
        ("Off", 10)
    );
    let blink = underglow[5].speed.unwrap();
    assert_eq!((blink.min, blink.max, blink.current), (10, 3, 6));
}
