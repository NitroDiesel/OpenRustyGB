//! Software-only checks. Nothing here enumerates, opens, or writes to a USB device.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use super::*;

type Reply = (Vec<u8>, usize, Result<(), TransferError>);

#[derive(Default)]
struct Log {
    requests: Vec<(Vec<u8>, usize, Duration)>,
    halts_cleared: usize,
}

struct FakePipe {
    replies: VecDeque<Reply>,
    log: Arc<Mutex<Log>>,
}

impl Pipe for FakePipe {
    fn max_packet_size(&self) -> usize {
        64
    }

    fn transfer(&mut self, buffer: Buffer, timeout: Duration) -> Completion {
        self.log
            .lock()
            .unwrap()
            .requests
            .push((buffer.to_vec(), buffer.requested_len(), timeout));
        let (data, actual_len, status) = self.replies.pop_front().expect("unexpected transfer");
        Completion {
            buffer: Buffer::from(data),
            actual_len,
            status,
        }
    }

    fn clear_halt(&mut self) -> Result<(), nusb::Error> {
        self.log.lock().unwrap().halts_cleared += 1;
        Ok(())
    }
}

fn open_fake(windows: bool, replies: Vec<Reply>) -> (OpenPipe, Arc<Mutex<Log>>) {
    let log = Arc::new(Mutex::new(Log::default()));
    let fake = FakePipe {
        replies: replies.into(),
        log: Arc::clone(&log),
    };
    let mut pipe = OpenPipe::new(0x81, Box::new(fake));
    pipe.keep_excess = windows;
    pipe.clear_stalls = windows;
    (pipe, log)
}

fn received(data: &[u8]) -> Reply {
    (data.to_vec(), data.len(), Ok(()))
}

#[test]
fn writes_send_exact_bytes_and_report_short_counts() {
    let (mut pipe, log) = open_fake(false, vec![(vec![1, 2, 3], 2, Ok(()))]);
    assert_eq!(pipe.write(&[1, 2, 3], INTERRUPT_TIMEOUT, false).unwrap(), 2);
    let log = log.lock().unwrap();
    assert_eq!(log.requests[0].0, [1, 2, 3]);
    assert_eq!(log.requests[0].2, INTERRUPT_TIMEOUT);
}

#[test]
fn short_reads_request_whole_packets_and_leave_the_tail_untouched() {
    let (mut pipe, log) = open_fake(false, vec![received(&[7, 8])]);
    let mut data = [0xEE; 3];
    assert_eq!(pipe.read(&mut data, BULK_TIMEOUT).unwrap(), 2);
    assert_eq!(data, [7, 8, 0xEE]);
    let log = log.lock().unwrap();
    assert_eq!(log.requests[0].1, 64);
    assert_eq!(log.requests[0].2, BULK_TIMEOUT);
}

#[test]
fn excess_input_is_an_error_without_partial_reads() {
    let (mut pipe, _) = open_fake(false, vec![received(&[1, 2, 3, 4]), received(&[9])]);
    let mut data = [0; 3];
    assert!(matches!(
        pipe.read(&mut data, BULK_TIMEOUT),
        Err(UsbError::Overflow {
            capacity: 3,
            received: 4
        })
    ));
    assert_eq!(data, [0; 3]);
    assert_eq!(pipe.read(&mut data, BULK_TIMEOUT).unwrap(), 1);
    assert_eq!(data[0], 9);
}

#[test]
fn excess_input_is_kept_for_the_next_windows_read_until_recovery() {
    let (mut pipe, log) = open_fake(
        true,
        vec![received(&[1, 2, 3, 4]), received(&[5, 6]), received(&[7])],
    );
    let mut data = [0; 3];
    assert_eq!(pipe.read(&mut data, BULK_TIMEOUT).unwrap(), 3);
    assert_eq!(pipe.read(&mut data, BULK_TIMEOUT).unwrap(), 1);
    assert_eq!(data[0], 4);
    assert_eq!(log.lock().unwrap().requests.len(), 1);

    assert_eq!(pipe.read(&mut data[..1], BULK_TIMEOUT).unwrap(), 1);
    pipe.recover().unwrap();
    assert_eq!(log.lock().unwrap().halts_cleared, 1);
    assert_eq!(pipe.read(&mut data, BULK_TIMEOUT).unwrap(), 1);
    assert_eq!(data[0], 7);
}

#[test]
fn only_bulk_timeouts_keep_partial_progress() {
    let timed_out = |data: &[u8], actual_len| -> Reply {
        (data.to_vec(), actual_len, Err(TransferError::Cancelled))
    };
    let (mut pipe, _) = open_fake(
        false,
        vec![
            timed_out(&[1; 4], 2),
            timed_out(&[1; 4], 2),
            timed_out(&[1; 4], 0),
            timed_out(&[7, 8], 2),
            timed_out(&[], 0),
        ],
    );
    assert!(matches!(
        pipe.write(&[1; 4], INTERRUPT_TIMEOUT, false),
        Err(UsbError::Timeout)
    ));
    assert_eq!(pipe.write(&[1; 4], BULK_TIMEOUT, true).unwrap(), 2);
    assert!(matches!(
        pipe.write(&[1; 4], BULK_TIMEOUT, true),
        Err(UsbError::Timeout)
    ));
    let mut data = [0xEE; 3];
    assert_eq!(pipe.read(&mut data, BULK_TIMEOUT).unwrap(), 2);
    assert_eq!(data, [7, 8, 0xEE]);
    assert!(matches!(
        pipe.read(&mut data, BULK_TIMEOUT),
        Err(UsbError::Timeout)
    ));
}

#[test]
fn partial_progress_does_not_hide_other_failures() {
    let (mut pipe, _) = open_fake(
        false,
        vec![(vec![1; 4], 2, Err(TransferError::Disconnected))],
    );
    assert!(matches!(
        pipe.write(&[1; 4], BULK_TIMEOUT, true),
        Err(UsbError::Transfer(TransferError::Disconnected))
    ));
}

#[test]
fn only_unconfigured_devices_offer_configurations() {
    assert_eq!(unconfigured_values(false, 2, vec![3, 1]), [3, 1]);
    assert!(unconfigured_values(true, 1, vec![1]).is_empty());
    // An unreadable descriptor could belong to the active configuration.
    assert!(unconfigured_values(false, 2, vec![1]).is_empty());
    assert!(unconfigured_values(false, 1, vec![0]).is_empty());
    assert!(unconfigured_values(false, 0, vec![]).is_empty());
}

#[test]
fn reset_retries_only_cover_devices_that_are_still_starting() {
    for kind in [ErrorKind::NotFound, ErrorKind::Disconnected] {
        assert!(open_may_recover(kind));
        assert!(claim_may_recover(kind, None));
    }
    for kind in [
        ErrorKind::Busy,
        ErrorKind::PermissionDenied,
        ErrorKind::Unsupported,
    ] {
        assert!(!open_may_recover(kind));
        assert!(!claim_may_recover(kind, Some(IO_RETURN_NO_RESOURCES)));
    }
    assert!(open_may_recover(ErrorKind::Other));
    assert!(claim_may_recover(
        ErrorKind::Other,
        Some(IO_RETURN_NO_RESOURCES)
    ));
    assert!(!claim_may_recover(ErrorKind::Other, Some(0xE000_02BC)));
    assert!(!claim_may_recover(ErrorKind::Other, None));
}

#[test]
fn stalls_are_reported_and_only_windows_clears_them() {
    for (windows, cleared) in [(true, 1), (false, 0)] {
        let (mut pipe, log) = open_fake(windows, vec![(vec![], 0, Err(TransferError::Stall))]);
        assert!(matches!(
            pipe.write(&[1], BULK_TIMEOUT, true),
            Err(UsbError::Transfer(TransferError::Stall))
        ));
        assert_eq!(log.lock().unwrap().halts_cleared, cleared);
    }
}

#[test]
fn read_requests_round_up_and_reject_bad_packet_sizes() {
    for (len, expected) in [(0, 64), (3, 64), (32, 64), (64, 64), (65, 128)] {
        assert_eq!(read_request_len(len, 64).unwrap(), expected);
    }
    assert!(read_request_len(1, 0).is_err());
    assert!(read_request_len(usize::MAX, 64).is_err());
}

#[test]
fn control_setups_keep_every_field() {
    let setup = control_out_setup(0x40, 2, 0x0002, 0x1234, &[1, 2]).unwrap();
    assert_eq!(setup.control_type, ControlType::Vendor);
    assert_eq!(setup.recipient, Recipient::Device);
    assert_eq!((setup.request, setup.value, setup.index), (2, 2, 0x1234));
    assert_eq!(setup.data, [1, 2]);

    let setup = control_in_setup(0xA1, 1, 0x0300, 1, 9).unwrap();
    assert_eq!(setup.control_type, ControlType::Class);
    assert_eq!(setup.recipient, Recipient::Interface);
    assert_eq!((setup.request, setup.value), (1, 0x0300));
    assert_eq!((setup.index, setup.length), (1, 9));
}

#[test]
fn control_setups_refuse_wrong_directions_reserved_bits_and_oversize_data() {
    assert!(control_out_setup(0xC0, 0, 0, 0, &[]).is_err());
    assert!(control_in_setup(0x40, 0, 0, 0, 0).is_err());
    assert!(control_out_setup(0x60, 0, 0, 0, &[]).is_err());
    assert!(control_out_setup(0x44, 0, 0, 0, &[]).is_err());
    assert!(control_out_setup(0x40, 0, 0, 0, &vec![0; 0x1_0000]).is_err());
    assert!(control_in_setup(0xC0, 0, 0, 0, 0x1_0000).is_err());
}

#[test]
fn selection_refuses_missing_and_ambiguous_devices() {
    assert_eq!(select_unique(vec!['a'], 1, 2).unwrap(), 'a');
    assert!(matches!(
        select_unique(Vec::<char>::new(), 1, 2),
        Err(UsbError::NotFound {
            vendor_id: 1,
            product_id: 2
        })
    ));
    assert!(matches!(
        select_unique(vec!['a', 'b'], 1, 2),
        Err(UsbError::Ambiguous { count: 2, .. })
    ));
}

#[test]
fn bus_numbers_are_stable_and_unknown_buses_are_zero() {
    let roots = ordered_roots(["B", "A", "", "B"].into_iter().map(str::to_owned));
    let reversed = ordered_roots(["B", "", "A"].into_iter().map(str::to_owned));
    assert_eq!(bus_ordinal("A", &roots), 1);
    assert_eq!(bus_ordinal("B", &roots), 2);
    assert_eq!(bus_ordinal("B", &reversed), 2);
    assert_eq!(bus_ordinal("", &roots), 0);
    assert_eq!(bus_ordinal("C", &roots), 0);
    assert_eq!(parse_bus("012", 10), 12);
    assert_eq!(parse_bus("14", 16), 0x14);
    assert_eq!(parse_bus("PCIROOT(0)", 10), 0);
}
