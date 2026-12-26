use std::error::Error;
use std::fmt;

use crate::{ABI_VERSION, EFFECT_KIND, MANIFEST_API, MAX_LEDS};

/// Longest guest-controlled text kept in an error.
const MAX_TEXT_CHARS: usize = 200;

/// Why an effect was refused or stopped.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PluginError {
    /// The path is neither a `.orp.json` manifest nor a `.wasm` module.
    Extension,
    /// The manifest or module is a symbolic link.
    SymbolicLink,
    /// The file is missing, unreadable or not a regular file.
    Unreadable,
    /// The file is larger than the given number of bytes.
    TooLarge(usize),
    /// The manifest is malformed. The text names the problem.
    Manifest(&'static str),
    /// The manifest has another `api_version`.
    ApiVersion(i64),
    /// The manifest does not opt in to execution.
    NotAnEffect,
    /// The bytes are not a valid module within the host's limits.
    InvalidModule(String),
    /// The module imports something. The sandbox provides no imports.
    Import {
        /// Import module name.
        module: String,
        /// Import field name.
        name: String,
    },
    /// This required export is missing or has the wrong type.
    Export(&'static str),
    /// The guest reports another contract version.
    AbiVersion(u32),
    /// The LED count is zero or more than [`MAX_LEDS`].
    LedCount(usize),
    /// The module could not be instantiated, for example for exceeding memory.
    Instantiate(String),
    /// The guest declined this LED count.
    Declined,
    /// The guest's frame does not fit in its memory.
    FrameBounds,
    /// The guest used its whole fuel budget in one call.
    OutOfFuel,
    /// The guest passed its wall-clock deadline in one call.
    TimedOut,
    /// The guest trapped.
    Trap(String),
    /// `orp_render` returned this nonzero status.
    Render(i32),
    /// An earlier call failed, so the instance no longer runs.
    Stopped,
}

impl PluginError {
    pub(crate) fn invalid(error: &wasmi::Error) -> Self {
        Self::InvalidModule(printable(&error.to_string()))
    }

    pub(crate) fn instantiate(error: &wasmi::Error) -> Self {
        Self::Instantiate(printable(&error.to_string()))
    }

    pub(crate) fn trap(error: &wasmi::Error) -> Self {
        Self::Trap(printable(&error.to_string()))
    }

    pub(crate) fn import(module: &str, name: &str) -> Self {
        Self::Import {
            module: printable(module),
            name: printable(name),
        }
    }
}

/// Bound guest-controlled text and escape terminal control characters.
fn printable(text: &str) -> String {
    text.chars()
        .take(MAX_TEXT_CHARS)
        .flat_map(char::escape_debug)
        .collect()
}

impl fmt::Display for PluginError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Extension => {
                formatter.write_str("choose a .orp.json manifest or a .wasm effect module")
            }
            Self::SymbolicLink => formatter.write_str("symbolic links are not followed"),
            Self::Unreadable => formatter.write_str("plugin file could not be read"),
            Self::TooLarge(limit) => {
                write!(formatter, "plugin file is larger than {} KiB", limit / 1024)
            }
            Self::Manifest(problem) => write!(formatter, "invalid plugin manifest: {problem}"),
            Self::ApiVersion(found) => write!(
                formatter,
                "manifest has api_version {found}, but this host supports {MANIFEST_API}"
            ),
            Self::NotAnEffect => write!(
                formatter,
                "manifest does not declare \"kind\": \"{EFFECT_KIND}\""
            ),
            Self::InvalidModule(reason) => write!(formatter, "invalid effect module: {reason}"),
            Self::Import { module, name } => write!(
                formatter,
                "effect imports {module}.{name}, but the sandbox provides no imports"
            ),
            Self::Export(name) => write!(
                formatter,
                "effect export {name} is missing or has the wrong type"
            ),
            Self::AbiVersion(found) => write!(
                formatter,
                "effect uses contract version {found}, but this host supports {ABI_VERSION}"
            ),
            Self::LedCount(found) => write!(
                formatter,
                "effect LED count must be 1 to {MAX_LEDS}, not {found}"
            ),
            Self::Instantiate(reason) => write!(formatter, "effect could not start: {reason}"),
            Self::Declined => formatter.write_str("effect does not support this LED count"),
            Self::FrameBounds => formatter.write_str("effect frame is outside its memory"),
            Self::OutOfFuel => formatter.write_str("effect used its whole instruction budget"),
            Self::TimedOut => formatter.write_str("effect took too long"),
            Self::Trap(reason) => write!(formatter, "effect crashed: {reason}"),
            Self::Render(status) => write!(formatter, "effect reported error {status}"),
            Self::Stopped => formatter.write_str("effect stopped after an earlier error"),
        }
    }
}

impl Error for PluginError {}
