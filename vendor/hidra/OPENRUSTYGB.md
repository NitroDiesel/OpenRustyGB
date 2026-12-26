# macOS HID dependency

This directory contains the Rust source and MIT license from
[`hidra` 0.0.4](https://github.com/carlossless/hidra/tree/062693e7fbe4e7ff13450a7b72bd4f91a73c345d).
The manifest is the crate's original manifest. Examples and generated package
metadata are omitted. OpenRustyGB depends on it only for macOS, without default
features. It is a third-party library outside the application workspace.

The only source change is in `src/backend/macos.rs`. The reader now uses a
signalled stop source so closing before the first run-loop iteration cannot
lose a wakeup. It keeps its run loop alive until the owner finishes using it,
including on disconnect. The owner unregisters callbacks, signals shutdown,
joins the reader and closes the device before releasing its resources.

The macOS target compiles from Windows. Before shipping, test repeated immediate
close, unplug during a pending read, unplug during close, exclusive open,
report IDs and timeout behavior on macOS. Review this patch against any new
upstream release before dropping the local copy.
