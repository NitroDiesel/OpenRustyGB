//! Optional local artwork. Read bounded data from the Avalonia resource table.
//! Never load or execute the assembly, and decode only known PNGs.
use gpui::RenderImage;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};

const BLACK: [u8; 32] = [
    0x47, 0x2a, 0x19, 0xfc, 0xed, 0x53, 0xcd, 0xc9, 0xb2, 0xdd, 0x8a, 0x25, 0x58, 0xf5, 0xc3, 0x3e,
    0xce, 0xdb, 0xfa, 0x45, 0xaf, 0xe5, 0x04, 0xd8, 0xbd, 0x8d, 0xeb, 0xc6, 0x4b, 0x69, 0x0e, 0xc5,
];
const WHITE: [u8; 32] = [
    0xfb, 0x73, 0x77, 0x2c, 0x80, 0xf2, 0x82, 0x3e, 0xe9, 0xa0, 0xa1, 0x3d, 0xce, 0x07, 0x51, 0xbd,
    0xc6, 0x9f, 0xb3, 0xc1, 0xd1, 0xac, 0x73, 0x98, 0xc3, 0x63, 0xe1, 0xff, 0x5b, 0xca, 0x5f, 0x27,
];

pub(crate) fn mouse_resource(white: bool) -> (&'static str, [u8; 32]) {
    if white {
        ("/Mouses/PulsefireHaste2Series/White.png", WHITE)
    } else {
        ("/Mouses/PulsefireHaste2Series/Black.png", BLACK)
    }
}
pub(crate) fn load_image(resource: &str, hash: [u8; 32]) -> Option<RenderImage> {
    let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("NGENUITY/current/NGENUITY.Assets.dll");
    let mut file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut header = vec![0; 65536];
    file.read_exact(&mut header).ok()?;
    let bytes = verified_png(&mut file, &header, resource, hash)?;
    let mut rgba = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    if resource.starts_with("/Mouses/PulsefireHaste2Series/") {
        if rgba.dimensions() != (1282, 868) {
            return None;
        }
        // The existing wheel overlay uses coordinates within this crop.
        rgba = image::imageops::crop_imm(&rgba, 391, 0, 500, 868).to_image();
    }
    // GPUI's native renderer expects BGRA pixels.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(RenderImage::new([image::Frame::new(rgba)]))
}

fn verified_png(
    file: &mut (impl Read + Seek),
    header: &[u8],
    resource: &str,
    hash: [u8; 32],
) -> Option<Vec<u8>> {
    let index = header
        .windows(resource.len())
        .position(|w| w == resource.as_bytes())?
        + resource.len();
    let base = header.windows(8).position(|w| w == b"\x89PNG\r\n\x1a\n")?;
    let word = |i| Some(u32::from_le_bytes(header.get(i..i + 4)?.try_into().ok()?));
    let offset = u64::try_from(base).ok()? + u64::from(word(index)?);
    let length = usize::try_from(word(index + 4)?).ok()?;
    if !(8..=2 * 1024 * 1024).contains(&length) {
        return None;
    }
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes).ok()?;
    (<[u8; 32]>::from(Sha256::digest(&bytes)) == hash).then_some(bytes)
}

#[test]
fn only_complete_known_assets_are_accepted() {
    let name = "/Mouses/PulsefireHaste2Series/Black.png";
    let png = b"\x89PNG\r\n\x1a\n";
    let hash = Sha256::digest(png).into();
    let mut data = name.as_bytes().to_vec();
    let mut file = std::io::Cursor::new(Vec::new());
    assert!(verified_png(&mut file, &data, name, hash).is_none());
    data.extend_from_slice(&[0, 0, 0, 0, 8, 0, 0, 0]);
    data.extend_from_slice(png);
    assert!(verified_png(&mut file, &data, name, hash).is_none());
    file = std::io::Cursor::new(data.clone());
    assert!(verified_png(&mut file, &data, name, [0; 32]).is_none());
    assert!(verified_png(&mut file, &data, "/missing", hash).is_none());
    assert_eq!(verified_png(&mut file, &data, name, hash).unwrap(), png);
    data[name.len() + 4..name.len() + 8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(verified_png(&mut file, &data, name, hash).is_none());
}
