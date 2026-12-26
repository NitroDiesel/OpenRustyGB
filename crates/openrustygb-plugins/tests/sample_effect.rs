//! Checks the separately built Rust sample. It is ignored by default because the
//! workspace does not need the `wasm32-unknown-unknown` target.

use std::path::Path;
use std::time::Duration;

use openrustygb_domain::Rgb8;
use openrustygb_plugins::{EffectModule, FrameInput, Limits, MAX_LEDS};

#[test]
#[ignore = "build sample-effect for wasm32-unknown-unknown first"]
fn built_sample_renders_a_wave() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("sample-effect/target/wasm32-unknown-unknown/release/wave.wasm");
    let module = EffectModule::open(&path).unwrap();
    let mut effect = module.instantiate(MAX_LEDS, Limits::default()).unwrap();
    let color = Rgb8::new(254, 127, 0);
    let first = effect
        .render(FrameInput {
            time: Duration::ZERO,
            color,
        })
        .unwrap();
    assert_eq!(first[0], Rgb8::BLACK);
    assert_eq!(first[4], Rgb8::new(128, 64, 0));
    let later = effect
        .render(FrameInput {
            time: Duration::from_millis(508),
            color,
        })
        .unwrap();
    assert_eq!(later[0], color);
}
