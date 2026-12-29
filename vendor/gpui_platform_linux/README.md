# GPUI Linux platform

Source from the Apache-2.0 `gpui_platform_linux` 0.3.0 crate, upstream
revision `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9`. The Rust sources and
license are unchanged. OpenRustyGB disables publication and removes the
unconditional `font-kit` feature from the renderer dependency in the
normalized manifest. This selects GPUI's built-in Rust font matching and
avoids the bundled FreeType C build. We also omit the Wayland backend's
optional logging feature, which compiles C shims. X11 and Wayland stay enabled.

When updating GPUI, check whether the platform crate makes this feature
optional. If it does, use the registry release directly and remove this copy.
