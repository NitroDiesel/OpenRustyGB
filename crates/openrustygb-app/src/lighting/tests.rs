use super::*;
use std::collections::VecDeque;
use std::sync::Arc;

const COLOR: Rgb8 = Rgb8::new(0x11, 0x22, 0x33);
#[derive(Default)]
struct Fake {
    output: Vec<Vec<u8>>,
    features: Vec<Vec<u8>>,
    input: VecDeque<Vec<u8>>,
    replies: VecDeque<Vec<u8>>,
    pauses: Vec<u64>,
    fail_at: Option<usize>,
    echo_evision: bool,
}

impl LightingIo for Fake {
    fn output<const N: usize>(&mut self, bytes: [u8; N]) -> io::Result<()> {
        self.output.push(bytes.to_vec());
        if self.fail_at == Some(self.output.len()) {
            return Err(io::Error::other("disconnected"));
        }
        Ok(())
    }
    fn feature<const N: usize>(&mut self, bytes: [u8; N]) -> io::Result<()> {
        self.features.push(bytes.to_vec());
        Ok(())
    }
    fn get<const N: usize>(&mut self, id: u8) -> io::Result<[u8; N]> {
        let reply = self.replies.pop_front().unwrap();
        assert_eq!(reply[0], id);
        Ok(reply.try_into().unwrap())
    }
    fn read<const N: usize>(&mut self, dst: &mut [u8; N], timeout: i32) -> io::Result<usize> {
        if timeout == 0 {
            return Ok(0);
        }
        if self.echo_evision && self.input.is_empty() {
            dst.copy_from_slice(self.output.last().unwrap());
            return Ok(N);
        }
        let Some(reply) = self.input.pop_front() else {
            return Ok(0);
        };
        dst[..reply.len()].copy_from_slice(&reply);
        Ok(reply.len())
    }
    fn delay(&mut self, ms: u64) {
        self.pauses.push(ms);
    }
}

fn plan(vid: u16, pid: u16) -> Plan {
    Plan::new(vid, pid, COLOR).unwrap()
}

#[test]
fn evision_uses_firmware_slot_maps_and_rejects_undersized_layouts() {
    for (pid, lit) in [(0x5055, 79), (0x50f6, 82)] {
        let mut caps = vec![0; 64];
        caps[..10].copy_from_slice(&[4, 10, 0, 3, 7, 0, 0, 0, 0xaa, 0x55]);
        caps[13] = 128;
        let mut io = Fake {
            echo_evision: true,
            ..Fake::default()
        };
        io.input.push_back(caps.clone());
        let p = plan(0x320f, pid);
        p.apply(&mut io).unwrap();
        let mut data = Vec::new();
        for packet in &io.output[1..] {
            assert_eq!(packet[3], 0x12);
            assert_eq!(
                usize::from(u16::from_le_bytes([packet[5], packet[6]])),
                data.len()
            );
            data.extend_from_slice(&packet[8..8 + usize::from(packet[4])]);
        }
        assert_eq!(data.len(), 384);
        assert_eq!(
            data.as_chunks::<3>()
                .0
                .iter()
                .filter(|c| **c == [17, 34, 51])
                .count(),
            lit
        );
        assert_eq!(data[3 * 123] == 17, pid == 0x50f6);
        caps[13] = 125;
        io.input.push_back(caps);
        let n = io.output.len();
        assert!(p.apply(&mut io).is_err());
        assert_eq!(io.output.len(), n + 1);
    }
}

#[test]
fn every_dedicated_route_has_an_offline_plan_and_refuses_wrong_consent() {
    let mut count = 0;
    for row in registrations()
        .iter()
        .filter(|row| row.dedicated_lighting())
    {
        let (vendor, product) = row.ids.split_once(':').unwrap();
        let args = [vendor.to_owned(), product.to_owned(), "112233".to_owned()];
        run(&args, None).unwrap();
        let wrong = if row.persistent_confirmation() {
            DIRECT
        } else {
            SAVE
        };
        assert!(
            run(&args, Some(wrong))
                .unwrap_err()
                .to_string()
                .contains("requires")
        );
        count += 1;
    }
    assert_eq!(count, 18);
    assert!(Plan::new(0x2516, 0x014e, COLOR).is_err());
    assert!(run(&["2516".into(), "014f".into(), "bad".into()], Some(SAVE)).is_err());
}

#[test]
fn v3_reads_active_profile_and_uses_variant_report_lengths() {
    for pid in [0x014f, 0x016d, 0x01ee, 0x016f, 0x0183, 0x01f2, 0x01c3] {
        let mut fake = Fake::default();
        fake.input.push_back(vec![2, 0, 0, 0, 0, 0, 2]);
        plan(0x2516, pid).apply(&mut fake).unwrap();
        let wireless = matches!(pid, 0x0183 | 0x01f2 | 0x01c3);
        let ck = pid == 0x014f;
        assert_eq!(fake.output.len(), 3);
        assert!(
            fake.output
                .iter()
                .all(|r| r.len() == if wireless { 33 } else { 65 })
        );
        assert_eq!(fake.pauses, [if wireless { 20 } else { 3 }; 3]);
        assert_eq!(
            &fake.output[0][..7],
            &[
                0,
                2,
                0x81,
                if ck { 0x44 } else { 0x24 },
                if ck { 2 } else { 3 },
                1,
                0
            ]
        );
        assert_eq!(
            &fake.output[1][3..8],
            if ck {
                &[0xb2, 1, 1, 0, 0]
            } else {
                &[0x5a, 2, 1, 0, 0]
            }
        );
        assert_eq!(
            &fake.output[2][3..13],
            &[
                if ck { 0x22 } else { 0x92 },
                1,
                if ck { 9 } else { 10 },
                0,
                255,
                255,
                2,
                17,
                34,
                51
            ]
        );
        assert_eq!(fake.output[2][16], if ck { 0 } else { 6 });
    }
}

#[test]
fn v3_never_falls_back_to_profile_zero() {
    for bad in [vec![], vec![2; 6], vec![3; 7], vec![2, 0, 0, 0, 0, 0, 4]] {
        let mut io = Fake::default();
        io.input.push_back(bad);
        assert!(plan(0x2516, 0x016d).apply(&mut io).is_err());
        assert_eq!(io.output.len(), 1);
    }
}

#[test]
fn monitor_k500_and_lc_iii_use_distinct_frames() {
    let mut io = Fake::default();
    plan(0x187c, 0x1020).apply(&mut io).unwrap();
    assert_eq!(io.output[0].len(), 193);
    assert_eq!(
        &io.output[0][65..74],
        &[0x51, 0x87, 0xd0, 4, 9, 17, 34, 51, 100]
    );
    assert_eq!(io.output[0][65..=74].iter().fold(0, |x, b| x ^ b), 0x6e);
    plan(0x17ef, 0x60d5).apply(&mut io).unwrap();
    assert_eq!(io.features[0], [0, 20, 0, 90, 0, 0, 0, 0, 0]);
    assert_eq!(&io.output[1][17..20], &[17, 34, 51]);
    plan(0x0b05, 0x1b29).apply(&mut io).unwrap();
    assert_eq!(&io.output[2][..5], &[0xec, 0x40, 0, 255, 4]);
    assert_eq!(&io.output[2][5..17], &[17, 34, 51].repeat(4));
    assert_eq!(&io.output[2][17..20], &[0x77, 0x10, 0xf3]);
}

#[test]
fn v70_preserves_non_lighting_bytes_and_verifies_written_blocks() {
    let mut io = Fake::default();
    let before = [0xa5; 128];
    let mut palette = before;
    palette[24..48].copy_from_slice(&[17, 34, 51].repeat(8));
    let mut active = before;
    active[71..74].copy_from_slice(&[1, 255, 0]);
    for data in [before, before, palette, active] {
        io.input
            .extend(data.as_chunks::<64>().0.iter().map(|b| b.to_vec()));
    }
    for cmd in [0x82, 0x8c, 0x8c, 0x82, 0x0c, 0x8c, 0x0c, 0x8c] {
        io.replies.push_back(vec![0, cmd, 1, 0, 0, 0, 0, 0, 0]);
    }
    plan(0x04d9, 0xa1e8).apply(&mut io).unwrap();
    let bytes: Vec<_> = io
        .output
        .iter()
        .flat_map(|b| b[1..].iter().copied())
        .collect();
    assert_eq!(bytes, [palette, active].concat());
    assert!(
        io.features
            .iter()
            .all(|b| b.iter().copied().fold(0u8, u8::wrapping_add) == 255)
    );
    assert!(io.input.is_empty() && io.replies.is_empty());
}

#[test]
fn truncated_v70_read_never_sends_a_profile_write() {
    let mut io = Fake::default();
    io.replies.extend([
        vec![0, 0x82, 0, 0, 0, 0, 0, 0, 0],
        vec![0, 0x8c, 0, 0, 0, 0, 0, 0, 0],
    ]);
    io.input.extend([vec![0; 64], vec![0; 63]]);
    assert!(plan(0x04d9, 0xa1e8).apply(&mut io).is_err());
    assert_eq!(io.output, Vec::<Vec<u8>>::new());
    assert_eq!(io.features.len(), 2);
}

#[test]
fn ducky_leaves_paint_session_after_error() {
    let mut io = Fake::default();
    io.input.extend(vec![vec![0; 64]; 5]);
    let p = plan(0x04d9, 0x0245);
    p.apply(&mut io).unwrap();
    assert_eq!(&io.output[4][..8], &[0, 0xc0, 0, 0, 0, 17, 34, 51]);
    assert!(p.apply(&mut io).is_err());
    assert_eq!(&io.output.last().unwrap()[..3], &[0, 0x41, 0]);
}

#[test]
fn kraken_requires_topology_then_writes_grb_and_checks_ack() {
    let mut io = Fake::default();
    let mut response = vec![0; 512];
    response[..2].copy_from_slice(&[0x21, 3]);
    response[15] = 0x2a;
    let mut ack = vec![0; 16];
    ack[0] = 255;
    ack[1] = 1;
    ack[14] = 0x26;
    ack[15] = 0x14;
    io.input.extend([response, ack]);
    let p = plan(0x1e71, 0x3014);
    p.apply(&mut io).unwrap();
    assert_eq!(&io.output[1][4..76], &[34, 17, 51].repeat(24));
    assert_eq!(io.output[1].len(), 512);
    assert!(p.apply(&mut io).is_err());
    assert_eq!(io.output.len(), 3);
}

#[test]
fn mini_pairs_collections_and_releases_after_failure() {
    let rule = plan(0x1e7d, 0x2f09).rule;
    let ctrl = HidEndpointInfo::new(
        Arc::from(&b"ctrl"[..]),
        0x1e7d,
        0x2f09,
        1,
        0xff01,
        0,
        None,
        None,
        Some("one".into()),
    );
    let mut led = HidEndpointInfo::new(
        Arc::from(&b"led"[..]),
        0x1e7d,
        0x2f09,
        3,
        0xff00,
        0,
        None,
        None,
        Some("one".into()),
    );
    assert!(mini_led(std::slice::from_ref(&led), &ctrl, rule).is_ok());
    for serial in [None, Some(Arc::from("")), Some(Arc::from("  "))] {
        let mut unidentified = ctrl.clone();
        unidentified.serial_number.clone_from(&serial);
        led.serial_number = serial;
        assert!(mini_led(std::slice::from_ref(&led), &unidentified, rule).is_err());
    }
    led.serial_number.clone_from(&ctrl.serial_number);
    led.release_number = 1;
    assert!(mini_led(std::slice::from_ref(&led), &ctrl, rule).is_err());
    led.release_number = ctrl.release_number;
    led.serial_number = Some("two".into());
    assert!(mini_led(&[led], &ctrl, rule).is_err());
    assert!(unique(&[ctrl.clone(), ctrl], rule).is_err());
    let mut control = Fake::default();
    let mut lights = Fake::default();
    openrustygb_driver_roccat::direct::mini(&mut control, &mut lights, COLOR).unwrap();
    assert_eq!(lights.output.len(), 6);
    assert_eq!(&lights.output[0][..8], &[0, 0xa1, 1, 0x59, 1, 17, 34, 51]);
    assert_eq!(&lights.output[0][56..62], &[0, 0, 0, 17, 34, 51]);
    lights.fail_at = Some(8);
    assert!(openrustygb_driver_roccat::direct::mini(&mut control, &mut lights, COLOR).is_err());
    assert_eq!(control.features.last().unwrap(), &[14, 5, 0, 0, 0]);
    assert_eq!(control.pauses, [3000]);
    plan(0x1e7d, 0x2e22).apply(&mut control).unwrap();
    assert_eq!(&control.features[4][4..], &[17, 34, 51].repeat(4));
    assert_eq!(&control.features[5][..4], &[16, 16, 0, 255]);
}

#[test]
fn omni_requires_complete_lamparray_and_uses_reported_count() {
    let mut io = Fake::default();
    let mut desc = vec![5, 0x59, 9, 1, 0xa1, 1];
    assert!(omni(&mut io, &desc, COLOR).is_err());
    desc.extend([0x85, 7, 0x0b, 1, 0, 0, 0xff, 0xb1, 2]); // unrelated vendor Feature
    for (id, usage) in (1..=6).zip([2, 0x20, 0x22, 0x50, 0x60, 0x70]) {
        desc.extend([9, usage, 0xa1, 2, 0x85, id, 0xb1, 2, 0xc0]);
    }
    desc.push(0xc0);
    let mut attrs = vec![0; 23];
    attrs[0] = 1;
    attrs[1] = 9;
    io.replies.push_back(attrs);
    omni(&mut io, &desc, COLOR).unwrap();
    assert_eq!(io.features[0], [6, 0]);
    assert_eq!(io.features.len(), 3);
    assert_eq!(&io.features[2][..2], &[4, 1]);
}
