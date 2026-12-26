//! Optional, local NGENUITY artwork. The fallback depicts just the light zone.
use eframe::egui::{Color32, Context, Rect, Stroke, TextureId, Ui, vec2};

#[derive(Default)]
pub(super) struct Artwork {
    white: bool,
    #[cfg(windows)]
    load: Option<std::thread::JoinHandle<Option<[eframe::egui::TextureHandle; 2]>>>,
    #[cfg(windows)]
    pictures: Option<[eframe::egui::TextureHandle; 2]>,
    #[cfg(windows)]
    attempted: bool,
}

impl Artwork {
    #[cfg(windows)]
    pub(super) fn picture(&mut self, ctx: &Context, online: bool) -> Option<TextureId> {
        if !online {
            return None;
        }
        if !self.attempted {
            self.attempted = true;
            let context = ctx.clone();
            self.load = std::thread::Builder::new()
                .name("wheel-art".into())
                .spawn(move || local::load(&context))
                .ok();
        }
        if let Some(worker) = &self.load {
            if !worker.is_finished() {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
                return None;
            }
            self.pictures = self.load.take()?.join().ok().flatten();
        }
        Some(self.pictures.as_ref()?[usize::from(self.white)].id())
    }

    #[cfg(not(windows))]
    #[allow(clippy::unused_self)]
    pub(super) fn picture(&mut self, _: &Context, _: bool) -> Option<TextureId> {
        None
    }

    pub(super) fn caption(&mut self, ui: &mut Ui, available: bool) {
        if available {
            ui.horizontal_wrapped(|ui| {
                ui.label("Shell")
                    .on_hover_text("Local NGENUITY artwork. This only changes the preview.");
                ui.selectable_value(&mut self.white, false, "Black");
                ui.selectable_value(&mut self.white, true, "White");
            });
        } else {
            ui.label("Scroll wheel   /   Zone diagram");
        }
    }
}

pub(super) fn draw(ui: &Ui, rect: Rect, picture: Option<TextureId>, color: Color32) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter_at(rect);
    let (center, scale) = if let Some(id) = picture {
        // The 1282 x 868 image has transparent side margins. Use the middle 500 px.
        let scale = ((rect.width() - 8.) / 500.).min((rect.height() - 28.) / 868.);
        let bounds = Rect::from_center_size(rect.center(), vec2(500., 868.) * scale);
        let uv = Rect::from_min_max(eframe::egui::Pos2::ZERO, eframe::egui::pos2(1., 1.));
        p.image(id, bounds, uv, Color32::WHITE);
        (bounds.center_top() + vec2(-0.5, 168.5) * scale, scale)
    } else {
        let scale = (rect.height() / 242.).min(1.4);
        let center = rect.center();
        let wheel = Rect::from_center_size(center, vec2(62., 138.) * scale);
        p.rect_filled(wheel.expand(8.), 24, Color32::from_gray(42));
        p.rect_filled(wheel, 19, Color32::from_gray(12));
        for i in -6_i16..=6 {
            let at = center + vec2(0., f32::from(i) * 8.) * scale;
            p.line_segment(
                [at - vec2(14. * scale, 0.), at + vec2(14. * scale, 0.)],
                Stroke::new(2.0_f32, Color32::from_gray(75)),
            );
        }
        (center, scale)
    };
    // Wheel rails measured on the Haste 2 Series RGB reference (x 618/663, y 110..227).
    for side in [-1., 1.] {
        let mid = center + vec2(side * 22.5, 0.) * scale;
        let dy = vec2(0., 58.5) * scale;
        for (width, opacity) in [(23., 0.08), (12., 0.2), (4., 1.)] {
            p.line_segment(
                [mid - dy, mid + dy],
                Stroke::new((scale * width).max(1.5), color.gamma_multiply(opacity)),
            );
        }
    }
}

#[cfg(windows)]
mod local {
    use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
    use sha2::{Digest, Sha256};
    use std::io::{Read, Seek, SeekFrom};

    const BLACK: [u8; 32] = [
        0x47, 0x2a, 0x19, 0xfc, 0xed, 0x53, 0xcd, 0xc9, 0xb2, 0xdd, 0x8a, 0x25, 0x58, 0xf5, 0xc3,
        0x3e, 0xce, 0xdb, 0xfa, 0x45, 0xaf, 0xe5, 0x04, 0xd8, 0xbd, 0x8d, 0xeb, 0xc6, 0x4b, 0x69,
        0x0e, 0xc5,
    ];
    const WHITE: [u8; 32] = [
        0xfb, 0x73, 0x77, 0x2c, 0x80, 0xf2, 0x82, 0x3e, 0xe9, 0xa0, 0xa1, 0x3d, 0xce, 0x07, 0x51,
        0xbd, 0xc6, 0x9f, 0xb3, 0xc1, 0xd1, 0xac, 0x73, 0x98, 0xc3, 0x63, 0xe1, 0xff, 0x5b, 0xca,
        0x5f, 0x27,
    ];

    // Never load the assembly as code. Limit reads to its index and two known PNGs.
    pub(super) fn load(ctx: &Context) -> Option<[TextureHandle; 2]> {
        let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("NGENUITY/current/NGENUITY.Assets.dll");
        let mut file = std::fs::File::open(path).ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        let mut header = vec![0; 65536];
        file.read_exact(&mut header).ok()?;
        let mut texture = |name, hash| {
            let bytes = verified_png(&mut file, &header, name, hash)?;
            let rgba = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
                .ok()?
                .into_rgba8();
            if rgba.dimensions() != (1282, 868) {
                return None;
            }
            let pixels = image::imageops::crop_imm(&rgba, 391, 0, 500, 868).to_image();
            let image = ColorImage::from_rgba_unmultiplied([500, 868], pixels.as_raw());
            Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
        };
        Some([texture("Black", BLACK)?, texture("White", WHITE)?])
    }

    fn verified_png(
        file: &mut (impl Read + Seek),
        header: &[u8],
        name: &str,
        hash: [u8; 32],
    ) -> Option<Vec<u8>> {
        // In this Avalonia bundle, resource offsets are relative to the first PNG.
        // An unknown layout or asset fails closed before any image is decoded.
        let path = format!("/Mouses/PulsefireHaste2Series/{name}.png");
        let index = header
            .windows(path.len())
            .position(|w| w == path.as_bytes())?
            + path.len();
        let base = header.windows(8).position(|w| w == b"\x89PNG\r\n\x1a\n")?;
        let word = |i| Some(u32::from_le_bytes(header.get(i..i + 4)?.try_into().ok()?));
        let offset = u64::try_from(base).ok()? + u64::from(word(index)?);
        let length = usize::try_from(word(index + 4)?).ok()?;
        if !(1..=512 * 1024).contains(&length) {
            return None;
        }
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = vec![0; length];
        file.read_exact(&mut bytes).ok()?;
        (<[u8; 32]>::from(Sha256::digest(&bytes)) == hash).then_some(bytes)
    }

    #[test]
    fn unknown_or_truncated_assets_are_ignored() {
        let mut file = std::io::Cursor::new(vec![0; 128]);
        let mut header = b"/Mouses/PulsefireHaste2Series/Black.png".to_vec();
        assert!(verified_png(&mut file, &header, "Black", BLACK).is_none());
        header.extend_from_slice(b"\0\0\0\0\x08\0\0\0\x89PNG\r\n\x1a\n");
        assert!(verified_png(&mut file, &header, "Black", BLACK).is_none());
        assert!(verified_png(&mut file, &header, "White", WHITE).is_none());
    }
}
