//! Runs small effects through the public API. The fixtures are text so that no
//! prebuilt binary is checked in.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use openrustygb_domain::Rgb8;
use openrustygb_plugins::{
    Effect, EffectModule, FrameInput, Limits, MAX_LEDS, MAX_MANIFEST_BYTES, MAX_MODULE_BYTES,
    PluginError,
};

const GRADIENT: &str = include_str!("fixtures/gradient.wat");
const ENDLESS: &str = include_str!("fixtures/endless.wat");

/// Budget that only fuel can exhaust, however slow the test machine is.
const FUEL_ONLY: Limits = Limits {
    fuel: 1_000_000,
    time: Duration::from_secs(600),
};

fn load(text: &str) -> Result<EffectModule, PluginError> {
    EffectModule::from_bytes("test", &wat::parse_str(text).unwrap())
}

fn start(text: &str) -> Result<Effect, PluginError> {
    load(text)?.instantiate(4, FUEL_ONLY)
}

/// A module whose memory, `orp_init` body and `orp_render` body are given.
fn effect(memory: &str, init: &str, render: &str) -> String {
    format!(
        r#"(module
            (memory (export "memory") {memory})
            (func (export "orp_abi_version") (result i32) (i32.const 1))
            (func $init (export "orp_init") (param i32) (result i32) {init})
            (func $render (export "orp_render") (param i64 i32) (result i32) {render}))"#
    )
}

fn input(millis: u64) -> FrameInput {
    FrameInput {
        time: Duration::from_millis(millis),
        color: Rgb8::new(10, 20, 30),
    }
}

#[test]
fn valid_effect_renders_and_keeps_its_state() {
    let mut effect = start(GRADIENT).unwrap();
    assert_eq!(effect.led_count(), 4);
    assert_eq!(
        effect.render(input(5)).unwrap(),
        [
            Rgb8::new(10, 25, 30),
            Rgb8::new(11, 25, 30),
            Rgb8::new(12, 25, 30),
            Rgb8::new(13, 25, 30),
        ]
    );
    assert_eq!(effect.render(input(7)).unwrap()[3], Rgb8::new(13, 27, 31));
}

#[test]
fn instances_do_not_share_state() {
    let module = load(GRADIENT).unwrap();
    let mut first = module.instantiate(1, FUEL_ONLY).unwrap();
    first.render(input(0)).unwrap();
    let mut second = module.instantiate(1, FUEL_ONLY).unwrap();
    assert_eq!(second.render(input(0)).unwrap(), [Rgb8::new(10, 20, 30)]);
}

#[test]
fn led_count_is_bounded() {
    let module = load(GRADIENT).unwrap();
    for count in [0, MAX_LEDS + 1, usize::MAX] {
        assert_eq!(
            module.instantiate(count, FUEL_ONLY).unwrap_err(),
            PluginError::LedCount(count)
        );
    }
    let mut largest = module.instantiate(MAX_LEDS, FUEL_ONLY).unwrap();
    assert_eq!(largest.render(input(0)).unwrap().len(), MAX_LEDS);
}

#[test]
fn endless_effect_runs_out_of_fuel_and_stays_stopped() {
    let mut effect = start(ENDLESS).unwrap();
    assert_eq!(effect.render(input(0)), Err(PluginError::OutOfFuel));
    assert_eq!(effect.render(input(0)), Err(PluginError::Stopped));
}

#[test]
fn endless_effect_hits_the_deadline_before_a_huge_fuel_budget() {
    let limits = Limits {
        fuel: u64::MAX,
        time: Duration::from_millis(20),
    };
    let mut effect = load(ENDLESS).unwrap().instantiate(1, limits).unwrap();
    assert_eq!(effect.render(input(0)), Err(PluginError::TimedOut));
}

#[test]
fn fuel_also_bounds_the_setup_calls() {
    let endless = "(loop $forever (br $forever)) (unreachable)";
    assert_eq!(
        start(&effect("1", endless, "(i32.const 0)")).unwrap_err(),
        PluginError::OutOfFuel
    );
}

/// The loop, `memory.grow` and `memory.fill` each cross slices of fuel. Pausing
/// must not repeat, skip or corrupt any of them.
#[test]
fn work_that_spans_fuel_slices_gives_the_same_result() {
    let render = "(local $i i32) (local $sum i32)
        (loop $next
          (local.set $sum (i32.add (local.get $sum) (local.get $i)))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if $next (i32.lt_u (local.get $i) (i32.const 100000))))
        (drop (memory.grow (i32.const 60)))
        (local.set $i (i32.const 0))
        (loop $fill
          (memory.fill (i32.const 0) (local.get $i) (i32.const 3997696))
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if $fill (i32.lt_u (local.get $i) (i32.const 8))))
        (i32.store (i32.const 16) (local.get $sum))
        (i32.store8 (i32.const 19) (memory.size))
        (i32.const 0)";
    let limits = Limits {
        fuel: 10_000_000,
        ..FUEL_ONLY
    };
    let mut effect = load(&effect("1", "(i32.const 16)", render))
        .unwrap()
        .instantiate(4, limits)
        .unwrap();
    let [red, green, blue, _] = (0..100_000_u32).fold(0, u32::wrapping_add).to_le_bytes();
    assert_eq!(
        effect.render(input(0)).unwrap(),
        [
            Rgb8::new(red, green, blue),
            Rgb8::new(61, 7, 7),
            Rgb8::new(7, 7, 7),
            Rgb8::new(7, 7, 7),
        ]
    );
}

#[test]
fn traps_and_error_statuses_stop_the_effect() {
    let mut trap = start(&effect("1", "(i32.const 16)", "(unreachable)")).unwrap();
    assert!(matches!(trap.render(input(0)), Err(PluginError::Trap(_))));
    assert_eq!(trap.render(input(0)), Err(PluginError::Stopped));

    let mut failure = start(&effect("1", "(i32.const 16)", "(i32.const 7)")).unwrap();
    assert_eq!(failure.render(input(0)), Err(PluginError::Render(7)));
    assert_eq!(failure.render(input(0)), Err(PluginError::Stopped));

    let recursion = "(call $render (local.get 0) (local.get 1))";
    let mut recursive = start(&effect("1", "(i32.const 16)", recursion)).unwrap();
    assert!(matches!(
        recursive.render(input(0)),
        Err(PluginError::Trap(_))
    ));
}

#[test]
fn guest_memory_is_bounded() {
    // Growth past the limit fails inside the guest, which then reports it.
    let grow = "(i32.eq (memory.grow (i32.const 64)) (i32.const -1))";
    let mut growing = start(&effect("1", "(i32.const 16)", grow)).unwrap();
    assert_eq!(growing.render(input(0)), Err(PluginError::Render(1)));

    assert!(matches!(
        start(&effect("65", "(i32.const 16)", "(i32.const 0)")),
        Err(PluginError::Instantiate(_))
    ));
}

#[test]
fn frame_pointer_is_checked() {
    for (pointer, expected) in [
        ("0", Some(PluginError::Declined)),
        ("65524", None),
        ("65525", Some(PluginError::FrameBounds)),
        ("-1", Some(PluginError::FrameBounds)),
    ] {
        let init = format!("(i32.const {pointer})");
        assert_eq!(
            start(&effect("1", &init, "(i32.const 0)")).err(),
            expected,
            "pointer {pointer}"
        );
    }
}

#[test]
fn imports_are_refused_with_escaped_names() {
    let wasi = r#"(module (import "wasi_snapshot_preview1" "fd_write"
        (func (param i32 i32 i32 i32) (result i32))))"#;
    assert_eq!(
        load(wasi).unwrap_err(),
        PluginError::Import {
            module: "wasi_snapshot_preview1".to_owned(),
            name: "fd_write".to_owned(),
        }
    );
    let hostile = load(r#"(module (import "\1b[2J" "memory" (memory 1)))"#).unwrap_err();
    assert!(!hostile.to_string().contains('\u{1b}'), "{hostile}");
}

#[test]
fn contract_mismatches_are_refused() {
    assert_eq!(load("(module)").unwrap_err(), PluginError::Export("memory"));
    let valid = effect("1", "(i32.const 16)", "(i32.const 0)");
    for (from, to, expected) in [
        (
            "orp_abi_version",
            "other",
            PluginError::Export("orp_abi_version"),
        ),
        (
            "(param i64 i32)",
            "(param i32 i32)",
            PluginError::Export("orp_render"),
        ),
        (
            "(result i32) (i32.const 1)",
            "(result i32) (i32.const 2)",
            PluginError::AbiVersion(2),
        ),
    ] {
        let changed = valid.replace(from, to);
        assert_ne!(changed, valid);
        assert_eq!(start(&changed).unwrap_err(), expected);
    }
}

#[test]
fn invalid_modules_are_refused() {
    let start_function = "(module (memory (export \"memory\") 1) (func $run) (start $run))";
    assert!(matches!(
        load(start_function),
        Err(PluginError::InvalidModule(_))
    ));
    // The body is invalid: orp_render must leave an i32.
    let mistyped = effect("1", "(i32.const 16)", "(i64.const 0)");
    assert!(matches!(
        load(&mistyped),
        Err(PluginError::InvalidModule(_))
    ));

    for bytes in [&b""[..], b"MZ\x90\0", GRADIENT.as_bytes()] {
        assert!(matches!(
            EffectModule::from_bytes("test", bytes),
            Err(PluginError::InvalidModule(_))
        ));
    }
    assert_eq!(
        EffectModule::from_bytes("test", &vec![0; MAX_MODULE_BYTES + 1]).unwrap_err(),
        PluginError::TooLarge(MAX_MODULE_BYTES)
    );
}

#[test]
fn effects_can_move_to_a_worker_thread() {
    let mut effect = start(GRADIENT).unwrap();
    let frame = std::thread::spawn(move || effect.render(input(0)).map(<[Rgb8]>::to_vec))
        .join()
        .unwrap();
    assert_eq!(frame.unwrap().len(), 4);
}

#[test]
fn files_open_directly_or_through_an_opt_in_manifest() {
    let folder = TempDir::new();
    // The sample's own manifest, with a fixture standing in for its built module.
    folder.write("wave.wasm", &wat::parse_str(GRADIENT).unwrap());
    let manifest = folder.write(
        "wave.orp.json",
        include_bytes!("../sample-effect/wave.orp.json"),
    );
    let opened = EffectModule::open(&manifest).unwrap();
    assert_eq!(opened.name(), "Wave");
    let mut effect = opened.instantiate(2, FUEL_ONLY).unwrap();
    assert_eq!(effect.render(input(0)).unwrap()[1], Rgb8::new(11, 20, 30));

    let direct = EffectModule::open(&folder.path().join("wave.wasm")).unwrap();
    assert_eq!(direct.name(), "wave.wasm");

    let metadata = folder.write("old.orp.json", br#"{"name":"Old","api_version":1}"#);
    assert_eq!(
        EffectModule::open(&metadata).unwrap_err(),
        PluginError::NotAnEffect
    );
}

#[test]
fn unusable_files_are_refused() {
    let folder = TempDir::new();
    let big_module = folder.write("big.wasm", &vec![0; MAX_MODULE_BYTES + 1]);
    let big_manifest = folder.write("big.orp.json", &vec![b' '; MAX_MANIFEST_BYTES + 1]);
    let native = folder.write("native.dll", b"MZ");
    let directory = folder.path().join("folder.wasm");
    fs::create_dir(&directory).unwrap();
    for (path, expected) in [
        (big_module, PluginError::TooLarge(MAX_MODULE_BYTES)),
        (big_manifest, PluginError::TooLarge(MAX_MANIFEST_BYTES)),
        (native, PluginError::Extension),
        (directory, PluginError::Unreadable),
        (folder.path().join("missing.wasm"), PluginError::Unreadable),
    ] {
        assert_eq!(EffectModule::open(&path).unwrap_err(), expected);
    }
}

#[test]
fn linked_manifests_and_modules_are_refused() {
    let outside = TempDir::new();
    let module = outside.write("real.wasm", &wat::parse_str(GRADIENT).unwrap());
    let folder = TempDir::new();
    let link = folder.path().join("linked.wasm");
    if !link_file(&module, &link) {
        eprintln!("skipped: this account cannot create symbolic links");
        return;
    }
    let manifest = folder.write(
        "demo.orp.json",
        br#"{"name":"Demo","api_version":1,"kind":"wasm-effect","module":"linked.wasm"}"#,
    );
    let linked_manifest = outside.path().join("demo.orp.json");
    assert!(link_file(&manifest, &linked_manifest));
    for path in [link, manifest, linked_manifest] {
        assert_eq!(
            EffectModule::open(&path).unwrap_err(),
            PluginError::SymbolicLink
        );
    }
}

static NEXT_DIRECTORY: AtomicU32 = AtomicU32::new(0);

/// A directory that is removed when the test ends, including on failure.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "openrustygb-plugins-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn link_file(target: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

/// Windows needs Developer Mode or elevation to create a link.
#[cfg(windows)]
fn link_file(target: &Path, link: &Path) -> bool {
    std::os::windows::fs::symlink_file(target, link).is_ok()
}
