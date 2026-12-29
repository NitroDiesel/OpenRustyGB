//! Sandboxed `WebAssembly` lighting effects.
//!
//! An effect is a core `WebAssembly` module with no imports. It receives a time
//! and a base color and writes one RGB frame into its own memory. It has no
//! access to files, devices, the network, clocks or the process.
//!
//! The module runs in the `wasmi` interpreter, so the host never generates or
//! loads native code. Every guest call has a fuel budget and a wall-clock
//! deadline. Memory, module size and frame size are bounded too.
//!
//! Nothing here runs implicitly. [`EffectModule::open`] reads and validates a
//! file. Guest code first runs in [`EffectModule::instantiate`].
//!
//! The guest contract is in `docs/architecture/effect-plugins.md`.

#![forbid(unsafe_code)]

mod error;
mod host;
mod source;

pub use error::PluginError;
pub use host::{Effect, EffectModule, FrameInput, Limits};
pub use source::Manifest as EffectManifest;

/// Version of the guest contract. `orp_abi_version` must return this value.
pub const ABI_VERSION: u32 = 1;
/// Manifest `api_version`, shared with the metadata scan in `openrustygb-ui`.
pub const MANIFEST_API: i64 = 1;
/// Manifest `kind` that opts a plugin in to execution.
pub const EFFECT_KIND: &str = "wasm-effect";

/// Most LEDs one effect instance can drive.
pub const MAX_LEDS: usize = 4096;
/// Largest linear memory a guest can own.
pub const MAX_MEMORY_BYTES: usize = 4 * 1024 * 1024;
/// Largest module file that is read.
pub const MAX_MODULE_BYTES: usize = 1024 * 1024;
/// Largest manifest file that is read.
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
