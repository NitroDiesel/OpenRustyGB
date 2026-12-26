//! Runs one validated effect in the interpreter.

use std::path::Path;
use std::time::{Duration, Instant};

use openrustygb_domain::Rgb8;
use wasmi::{
    CompilationMode, Config, EnforcedLimits, Engine, ExternType, Instance, Memory, Module, Store,
    StoreLimits, StoreLimitsBuilder, TrapCode, TypedFunc, TypedResumableCall, ValType, WasmParams,
    WasmResults,
};

use crate::{ABI_VERSION, MAX_LEDS, MAX_MEMORY_BYTES, MAX_MODULE_BYTES, PluginError, source};

const MEMORY: &str = "memory";
const ABI: &str = "orp_abi_version";
const INIT: &str = "orp_init";
const RENDER: &str = "orp_render";

/// Fuel granted between two deadline checks.
const FUEL_SLICE: u64 = 100_000;
const MAX_STACK_BYTES: usize = 256 * 1024;
const MAX_CALL_DEPTH: usize = 256;
const MAX_TABLE_ELEMENTS: usize = 4096;
const BYTES_PER_LED: usize = 3;

/// Budget for each guest call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// Interpreter fuel. Most instructions cost one unit.
    pub fuel: u64,
    /// Wall-clock time, checked between slices of fuel.
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            fuel: 10_000_000,
            time: Duration::from_millis(100),
        }
    }
}

/// Values the host passes to one frame.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FrameInput {
    /// Time since the effect started. The guest has no clock of its own.
    pub time: Duration,
    /// Color chosen by the user.
    pub color: Rgb8,
}

/// A validated effect that has not run any guest code.
#[derive(Clone, Debug)]
pub struct EffectModule {
    name: String,
    module: Module,
}

impl EffectModule {
    /// Read and validate a `.wasm` module, or the module named by a `.orp.json`
    /// manifest whose `kind` is [`crate::EFFECT_KIND`].
    ///
    /// # Errors
    ///
    /// Returns an error for links, oversized or unreadable files, manifests that
    /// do not opt in, and every case listed for [`EffectModule::from_bytes`].
    pub fn open(path: &Path) -> Result<Self, PluginError> {
        let source = source::read(path)?;
        Self::from_bytes(source.name, &source.wasm)
    }

    /// Validate module bytes. Text-format modules are not accepted.
    ///
    /// # Errors
    ///
    /// Returns an error when the module is invalid or too large, has an import or
    /// a start function, or lacks a required export.
    pub fn from_bytes(name: impl Into<String>, wasm: &[u8]) -> Result<Self, PluginError> {
        if wasm.len() > MAX_MODULE_BYTES {
            return Err(PluginError::TooLarge(MAX_MODULE_BYTES));
        }
        let engine = Engine::new(&config());
        let module = Module::new(&engine, wasm).map_err(|error| PluginError::invalid(&error))?;
        if let Some(import) = module.imports().next() {
            return Err(PluginError::import(import.module(), import.name()));
        }
        check_exports(&module)?;
        Ok(Self {
            name: name.into(),
            module,
        })
    }

    /// Manifest name, or the file name of an explicit module.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Start one instance and let the guest prepare its frame buffer.
    ///
    /// This is the first point where guest code runs.
    ///
    /// # Errors
    ///
    /// Returns an error when the LED count is out of range, the module exceeds a
    /// memory limit, the contract version differs, or a guest call fails.
    pub fn instantiate(&self, led_count: usize, limits: Limits) -> Result<Effect, PluginError> {
        let guest_leds = i32::try_from(led_count)
            .ok()
            .filter(|_| (1..=MAX_LEDS).contains(&led_count))
            .ok_or(PluginError::LedCount(led_count))?;
        let mut store = Store::new(
            self.module.engine(),
            StoreLimitsBuilder::new()
                .instances(1)
                .memories(1)
                .memory_size(MAX_MEMORY_BYTES)
                .tables(1)
                .table_elements(MAX_TABLE_ELEMENTS)
                .build(),
        );
        store.limiter(|limits| limits);
        let instance = Instance::new(&mut store, &self.module, &[])
            .map_err(|error| PluginError::instantiate(&error))?;
        let memory = instance
            .get_memory(&store, MEMORY)
            .ok_or(PluginError::Export(MEMORY))?;
        let abi: TypedFunc<(), i32> = function(instance, &store, ABI)?;
        let init: TypedFunc<i32, i32> = function(instance, &store, INIT)?;
        let render = function(instance, &store, RENDER)?;

        let version = call(&mut store, abi, (), limits)?.cast_unsigned();
        if version != ABI_VERSION {
            return Err(PluginError::AbiVersion(version));
        }
        let pointer = call(&mut store, init, guest_leds, limits)?.cast_unsigned();
        if pointer == 0 {
            return Err(PluginError::Declined);
        }
        let offset = usize::try_from(pointer).map_err(|_| PluginError::FrameBounds)?;
        guest_frame(&store, memory, offset, led_count)?;
        Ok(Effect {
            store,
            memory,
            render,
            limits,
            offset,
            frame: vec![Rgb8::BLACK; led_count],
            stopped: false,
        })
    }
}

/// One running effect. Rendering reuses the instance and the frame buffer.
#[derive(Debug)]
pub struct Effect {
    store: Store<StoreLimits>,
    memory: Memory,
    render: TypedFunc<(i64, i32), i32>,
    limits: Limits,
    offset: usize,
    frame: Vec<Rgb8>,
    stopped: bool,
}

impl Effect {
    /// Number of colors in each frame.
    #[must_use]
    pub fn led_count(&self) -> usize {
        self.frame.len()
    }

    /// Render one frame in memory. This does not touch a device.
    ///
    /// # Errors
    ///
    /// Returns an error when the guest traps, exceeds a limit or reports a
    /// failure. The instance then stays stopped, because its memory may be
    /// inconsistent. Later calls return [`PluginError::Stopped`].
    pub fn render(&mut self, input: FrameInput) -> Result<&[Rgb8], PluginError> {
        if self.stopped {
            return Err(PluginError::Stopped);
        }
        // Cleared only after a complete frame.
        self.stopped = true;
        let time = i64::try_from(input.time.as_millis()).unwrap_or(i64::MAX);
        let Rgb8 { r, g, b } = input.color;
        let color = i32::from_be_bytes([0, r, g, b]);
        let status = call(&mut self.store, self.render, (time, color), self.limits)?;
        if status != 0 {
            return Err(PluginError::Render(status));
        }
        let bytes = guest_frame(&self.store, self.memory, self.offset, self.frame.len())?;
        for (color, rgb) in self.frame.iter_mut().zip(bytes.as_chunks().0) {
            let [r, g, b] = *rgb;
            *color = Rgb8::new(r, g, b);
        }
        self.stopped = false;
        Ok(&self.frame)
    }
}

fn guest_frame(
    store: &Store<StoreLimits>,
    memory: Memory,
    offset: usize,
    led_count: usize,
) -> Result<&[u8], PluginError> {
    offset
        .checked_add(led_count * BYTES_PER_LED)
        .and_then(|end| memory.data(store).get(offset..end))
        .ok_or(PluginError::FrameBounds)
}

fn config() -> Config {
    let mut config = Config::default();
    config
        .consume_fuel(true)
        .allow_start_fn(false)
        .ignore_custom_sections(true)
        // Validates and translates every function before any of them runs, so a
        // bad function cannot surface in the middle of an effect.
        .compilation_mode(CompilationMode::Eager)
        .enforced_limits(EnforcedLimits::strict())
        .set_max_recursion_depth(MAX_CALL_DEPTH)
        .set_max_stack_height(MAX_STACK_BYTES)
        .wasm_multi_memory(false)
        .wasm_tail_call(false)
        .wasm_extended_const(false);
    config
}

/// Check the contract's export types before any instance exists.
fn check_exports(module: &Module) -> Result<(), PluginError> {
    if !matches!(module.get_export(MEMORY), Some(ExternType::Memory(_))) {
        return Err(PluginError::Export(MEMORY));
    }
    let functions: [(&'static str, &[ValType]); 3] = [
        (ABI, &[]),
        (INIT, &[ValType::I32]),
        (RENDER, &[ValType::I64, ValType::I32]),
    ];
    for (name, parameters) in functions {
        let matches = matches!(
            module.get_export(name),
            Some(ExternType::Func(found))
                if found.params() == parameters && found.results() == [ValType::I32]
        );
        if !matches {
            return Err(PluginError::Export(name));
        }
    }
    Ok(())
}

fn function<P, R>(
    instance: Instance,
    store: &Store<StoreLimits>,
    name: &'static str,
) -> Result<TypedFunc<P, R>, PluginError>
where
    P: WasmParams,
    R: WasmResults,
{
    instance
        .get_typed_func(store, name)
        .map_err(|_| PluginError::Export(name))
}

/// Call the guest with a fresh budget.
///
/// Fuel is granted in slices. The interpreter pauses when a slice is used up, so
/// the deadline holds without a watchdog thread.
fn call<P: WasmParams>(
    store: &mut Store<StoreLimits>,
    function: TypedFunc<P, i32>,
    parameters: P,
    limits: Limits,
) -> Result<i32, PluginError> {
    let started = Instant::now();
    let failed = |error: wasmi::Error| match error.as_trap_code() {
        Some(TrapCode::OutOfFuel) => PluginError::OutOfFuel,
        _ => PluginError::trap(&error),
    };
    // Fuel left over from the previous call is dropped.
    let first = limits.fuel.min(FUEL_SLICE);
    store.set_fuel(first).map_err(failed)?;
    let mut budget = limits.fuel - first;
    let mut state = function
        .call_resumable(&mut *store, parameters)
        .map_err(failed)?;
    loop {
        let paused = match state {
            TypedResumableCall::Finished(result) => return Ok(result),
            // Host functions do not exist here. Refuse rather than assume.
            TypedResumableCall::HostTrap(paused) => {
                return Err(PluginError::trap(paused.host_error()));
            }
            TypedResumableCall::OutOfFuel(paused) => paused,
        };
        if started.elapsed() >= limits.time {
            return Err(PluginError::TimedOut);
        }
        // One bulk memory instruction can need more than a slice.
        let available = budget.saturating_add(store.get_fuel().map_err(failed)?);
        let required = paused.required_fuel();
        if required > available {
            return Err(PluginError::OutOfFuel);
        }
        let grant = required.max(FUEL_SLICE).min(available);
        store.set_fuel(grant).map_err(failed)?;
        budget = available - grant;
        state = paused.resume(&mut *store).map_err(failed)?;
    }
}
