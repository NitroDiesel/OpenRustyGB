//! USB CDC frame planning for OS3 and Plus controllers. No serial port is opened.
use super::{CH32_MAP, DEFAULT_MAP, N16_MAP, Rgb8};

#[derive(Clone, Copy, Debug)]
pub struct Board {
    channels: &'static [u8],
    capacity: usize,
}

/// OS3 reuses several HID product IDs under a different vendor.
#[must_use]
pub fn identify(vendor: u16, product: u16) -> Option<Board> {
    if vendor != 0x3A59 {
        return None;
    }
    let (channels, capacity) = match product {
        0x2A32 => (&CH32_MAP[..], 256),
        0x2A16 => (&N16_MAP[..], 256),
        0x3335 => (&DEFAULT_MAP[..16], 256),
        0x2A08 | 0x92A8 => (&DEFAULT_MAP[..8], 126),
        0x2A01 => (&DEFAULT_MAP[..1], 630),
        _ => return None,
    };
    Some(Board { channels, capacity })
}

#[derive(Debug)]
pub struct Frame {
    /// A compact stream needs a confirmed channel map before its first
    /// frame and whenever zone lengths change.
    pub stream_map: Option<Box<[u8; 1024]>>,
    pub data: Vec<u8>,
}

impl Board {
    /// Encode zones in board order. Invalid channel counts and overlong
    /// strips are refused before allocating any output.
    #[must_use]
    pub fn frame(self, zones: &[&[Rgb8]]) -> Option<Frame> {
        if zones.len() != self.channels.len() || zones.iter().any(|z| z.len() > self.capacity) {
            return None;
        }
        let mut ordered = [&[][..]; 32];
        for (&channel, &zone) in self.channels.iter().zip(zones) {
            ordered[usize::from(channel)] = zone;
        }
        let channels = &ordered[..zones.len()];
        if channels.len() >= 16 {
            Some(compact(channels))
        } else {
            Some(blocks(channels, self.capacity))
        }
    }
}

fn blocks(channels: &[&[Rgb8]], capacity: usize) -> Frame {
    let leds = if channels.len() == 1 {
        channels[0].len().max(21)
    } else {
        capacity * channels.len()
    };
    let show = leds.div_ceil(21) * 64;
    let mut data = vec![0; show + 64];
    for (index, packet) in data[..show].as_chunks_mut::<64>().0.iter_mut().enumerate() {
        packet[0] = u8::try_from(index).expect("at most 48 blocks");
        for (pixel, out) in packet[1..].as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let pos = index * 21 + pixel;
            if let Some(rgb) = channels[pos / capacity].get(pos % capacity) {
                out.copy_from_slice(&[rgb.g, rgb.r, rgb.b]);
            }
        }
    }
    data[show] = 0xFF;
    Frame {
        stream_map: None,
        data,
    }
}

fn compact(channels: &[&[Rgb8]]) -> Frame {
    let mut map = Box::new([0; 1024]);
    map[..2].copy_from_slice(&[0x88, 1]);
    let mut data = Vec::new();
    let mut start = 0;
    let mut used = 0;
    for (i, channel) in channels.iter().enumerate() {
        let len = u16::try_from(channel.len()).expect("up to 256 LEDs");
        map[2 + i * 2..4 + i * 2].copy_from_slice(&len.to_be_bytes());
        if used + channel.len() > 339 {
            append_range(&mut data, channels, start, i, false);
            start = i;
            used = 0;
        }
        used += channel.len();
    }
    if used > 0 {
        append_range(&mut data, channels, start, channels.len(), true);
    }
    Frame {
        stream_map: Some(map),
        data,
    }
}

fn append_range(data: &mut Vec<u8>, channels: &[&[Rgb8]], start: usize, end: usize, show: bool) {
    let offset = data.len();
    data.extend([
        0x88,
        2,
        u8::try_from(start).unwrap(),
        u8::try_from(end - 1).unwrap(),
        u8::from(show),
    ]);
    for rgb in channels[start..end].iter().flat_map(|zone| zone.iter()) {
        data.extend([rgb.g, rgb.r, rgb.b]);
    }
    data.resize(offset + 1024, 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_are_grb_zero_padded_and_latched() {
        let board = identify(0x3A59, 0x2A01).unwrap();
        assert!(identify(0x16D5, 0x2A01).is_none());
        assert!(board.frame(&[]).is_none());
        assert!(board.frame(&[&[Rgb8::BLACK; 631]]).is_none());
        let frame = board.frame(&[&[Rgb8::new(1, 2, 3); 22]]).unwrap();
        assert_eq!(frame.data.len(), 192);
        assert_eq!(&frame.data[64..69], &[1, 2, 1, 3, 0]);
        assert_eq!(frame.data[128], 0xFF);
        assert!(frame.stream_map.is_none());
    }

    #[test]
    fn compact_reorders_channels_and_only_latches_the_final_packet() {
        let mut zones: [&[Rgb8]; 16] = [&[]; 16];
        let first = [Rgb8::new(1, 2, 3); 256];
        let second = [Rgb8::new(4, 5, 6); 84];
        zones[3] = &first;
        zones[2] = &second;
        let frame = identify(0x3A59, 0x2A16).unwrap().frame(&zones).unwrap();
        assert_eq!(&frame.stream_map.unwrap()[..6], &[0x88, 1, 1, 0, 0, 84]);
        assert_eq!(frame.data.len(), 2048);
        assert_eq!(&frame.data[..8], &[0x88, 2, 0, 0, 0, 2, 1, 3]);
        assert_eq!(&frame.data[1024..1032], &[0x88, 2, 1, 15, 1, 5, 4, 6]);
    }
}
