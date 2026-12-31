# Contracted controller families

This ledger records upstream family directories whose native implementation
has been replaced and deleted from the current tree. Git history retains the
pinned source and provenance.

The counts in the individual port notes describe the original migrations.
For current per-model data use the [December hardware catalog](hardware-catalog.md).
The latest pass expanded HID, GPU and serial coverage. It added separate
Palit V2 and Nollie CDC frame plans, with no live bus access.

## December 2026 additions

These entries cover the [December pin](december-2026.md). Tests cover device matching and command construction with fixtures. Physical behavior remains unverified for every row. The four CLI modules are in [the application](../../crates/openrustygb-app/src).

| Upstream family | Rust driver and tests | Implemented scope |
| --- | --- | --- |
| CorsairVoidController | [corsair-void](../../crates/drivers/corsair-void/src/lib.rs) | Void headset left and right colors, guarded three-second preview and lighting handoff. |
| FractalDesignController | [fractal-design](../../crates/drivers/fractal-design/src/lib.rs) | Scape headset with 12 LEDs. Streaming, custom slot 1 and off require persistent consent because slot selection remains. |
| FrameworkDesktopController | [framework-desktop](../../crates/drivers/framework-desktop/src/lib.rs) | Linux board and EC identification, 0x013A packet plans with 64-LED chunks and 128-LED cap. No live EC ioctl. |
| KlipschLuminaController | [klipsch-lumina](../../crates/drivers/klipsch-lumina/src/lib.rs) | ProMedia Lumina direct and firmware effects, 12 LEDs. Excluded from generic LampArray routing. Windows state read unavailable, commands refuse there. |
| MSIClutchController | [msi-clutch](../../crates/drivers/msi-clutch/src/lib.rs) | Clutch GM11 mode transactions, palette and motion controls. Every change requires persistent consent. |
| MSIFunctionLEDSuperIOController | [msi-function-led-superio](../../crates/drivers/msi-function-led-superio/src/lib.rs) | MS-7B78 board and chip checks and register plans. Offline only, no Super I/O access. |
| MSIMysticLightSMBusController | [msi-mystic-light-smbus](../../crates/drivers/msi-mystic-light-smbus/src/lib.rs) | MS-7B78 identity and signature checks, zone, direct and JRAINBOW plans. Offline only, no SMBus transfers. |
| MarsbackM1Controller | [marsback-m1](../../crates/drivers/marsback-m1/src/lib.rs) | M1 keyboard with 87 direct colors, separate backlight and underglow commands and explicit save. Writes require persistent consent. |
| RetroidAYNController | [retroid-ayn](../../crates/drivers/retroid-ayn/src/lib.rs) | Linux multicolor stick LEDs. Per-LED channel order, brightness and direct colors via fixed sysfs paths. |
| TurtleBeachKP7Controller | [turtle-beach-kp7](../../crates/drivers/turtle-beach-kp7/src/lib.rs) | KP7 direct frames with 33 colors and a guarded three-second preview. |

The upstream Palit consolidation removes separate Gainward and PNY directories. Their Rust implementations remain available pending device-by-device comparison. The checked inventory assigns only current upstream families.

## WinbondGamingKeyboardController

- Rust package: `openrustygb-driver-winbond-gaming-keyboard`
- Devices: Winbond `0416:B23C` gaming-keyboard firmware family, including Pulsar PCMK TKL and the upstream full-size/TKL layout variants
- Exact detector parity: VID:PID `0416:B23C`, HID usage `FF1B:0091`; upstream does not constrain interface number
- Preserved protocol: constructor firmware query `01 0D` with ten 150 ms timed-read retries; nine upstream modes and direction encoding; 64-byte mode report (`01 07`, byte 5 `0E`); eight 64-byte Direct reports (`01 09`, indices `0..7`, final payload length `12`) with native RGB `0..255` to `0..193` scaling; full-size/TKL key topology metadata
- Safety boundary: `probe-winbond-keyboard` performs HID enumeration only; `set-winbond-direct` and `set-winbond-mode` require `--confirm-reversible-write`, validated inputs, and one unambiguous endpoint before opening/writing hardware. No live write was executed during migration
- Verification: exact detector positives/negatives, info-query retry/filter tests, mode packet goldens, Direct header/scaling tests, model-specific color-count validation, topology/mode metadata, focused tests and strict Clippy, xtask inventory/source audit. Shared app compilation was subsequently blocked by concurrent malformed `fnatic-streak` integration at `main.rs:1`
- Deleted native files: all Winbond Gaming Keyboard detector/controller/RGB source and header files under `Controllers/WinbondGamingKeyboardController`

Physical Winbond/Pulsar hardware was not present for this contraction. The family remains release-blocked by the global hardware-evidence policy until matching hardware completes live tests.

## A4TechController

- Rust package: `openrustygb-driver-a4tech-bloody`
- Devices: A4Tech Bloody B820R keyboard; Bloody W60 Pro, W70 Max, W90 Max, W90 Pro mice; Bloody MP 50RS mousemat
- Exact detector parity: VID `09DA`; B820R `FA10` interface `2` usage `FF52:0210`; W60 Pro `37EA`/`FF33:0529`; W70 Max `79EF`/`FF33:0518`; W90 Max `3666`/`FF33:053D`; W90 Pro `39B6`/`FF33:054D`; MP 50RS `FA60`/`FFF2:6009`, all on interface `2`
- Preserved B820R protocol: native two-report gain/release lifecycle; six 64-byte Direct feature reports (`07..0C`) split at 58 keys into red, green, and blue planes; 104-key ANSI matrix and LED naming; Direct-only mode
- Preserved mouse/mousemat protocol: native two-report initialization and one 64-byte Direct feature report addressed by upstream physical LED IDs; exact W60 Pro, W70/W90, and MP 50RS zone layouts
- Safety boundary: `probe-a4tech-bloody` performs HID enumeration only and never opens hardware; `set-a4tech-b820r` and `set-a4tech-bloody` require `--confirm-reversible-write`, exact color counts, and one unambiguous endpoint before any HID open/write; no persistent-write path exists and no hardware write was executed during migration
- Verification: exact detector positives/negatives, lifecycle goldens, B820R split/plane/order goldens, physical-offset/layout tests, matrix/topology metadata checks, focused tests and strict Clippy; shared app compilation was concurrently blocked by unrelated MSI/Edifier work
- Deleted native files: both detector files and all Bloody B820R/Bloody Mouse controller/RGB source and header files under `Controllers/A4TechController`

Physical A4Tech/Bloody hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until matching
devices complete live tests.

## MSIOptixController

- Rust package: `openrustygb-driver-msi-optix`
- Device: MSI Optix MAG274QRF lighting endpoint, exact HID matcher `1462:3FA4`, interface `0`, usage `FF00:0001`
- Preserved protocol: one 168-byte feature report with report ID `72`; duplicated 11-byte mode block; Direct/per-LED RGB begins at byte `95`; mode-specific RGB repeats for 48 slots from byte `23`; native brightness `0..100`, speed `0..2`, and mode-dependent `0x80` flag semantics are preserved
- Preserved surface: 12-LED linear `Backside` zone and all 21 upstream modes/order, including Direct/Static sharing value `01` with distinct color semantics and upstream `Double_Meteor` naming
- Safety boundary: `probe-msi-optix` performs HID enumeration only; `set-msi-optix-direct` and `set-msi-optix-mode` require `--confirm-reversible-write`, validate settings/color shape before HID open, and refuse ambiguous exact endpoints. Upstream exposes no save path; no hardware write was executed during validation
- Verification: exact detector positives/negatives, duplicated-header and color-offset goldens, mysterious-flag checks, range/color-shape validation, topology/mode metadata, focused tests and strict Clippy, app guard regression, xtask ledger, and native deletion after focused parity validation
- Deleted native files: all five files under `Controllers/MSIOptixController`

Physical MSI Optix hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until matching
hardware completes live tests.

## NZXTHuePlusController

- Rust package: `openrustygb-driver-nzxt-hue-plus`
- Device: NZXT Hue+ USB serial lighting controller, exact VID `04D8`, PID `00DF`, at `256000` baud
- Preserved topology detection: each channel is queried by clearing RX, sending `8D <1|2>`, waiting 50 ms, and requiring a 5-byte reply; reply byte 3 selects the native `x8` versus `x10` LED-count multiplier, with the model bounded to the native 40-LED/channel zone maximum
- Preserved model: two manually configurable linear zones named `NZXT Hue+ RGB Header 1` and `NZXT Hue+ RGB Header 2`; Direct plus Fading, Rainbow Wave, Marquee, Cover Marquee, Alternating, Pulsing, Breathing, Alert, Candlelight, Wings, and Wave
- Preserved packet protocol: fixed 125-byte `4B` frames; wire channel is Rust zone index + 1, direction-left is bit 4, color index occupies bits 5..7 of byte 4, speed occupies bits 0..4, and color payload is GRB rather than RGB
- Preserved effect serialization: zero-color effects emit one packet; 1..8 mode-specific colors each expand to 40 repeated pixels and are sent as indexed packets; per-LED modes send up to 40 GRB colors in one packet; every packet keeps the native 5 ms inter-packet delay
- Safety boundary: `probe-nzxt-hue-plus` enumerates matching USB serial ports only and does not open a port or issue topology requests; guarded write commands require `--confirm-reversible-write`, an explicit enumerated port name, and channel 0 or 1 before any serial open/write
- Verification: topology request/scaling golden, Direct 125-byte GRB packet golden, direction/index bitfield golden, indexed-effect expansion, dynamic model/timing checks, 5/5 focused tests, focused rustfmt, strict Clippy; app compilation advanced past all Hue+ integration and is currently blocked only by unrelated concurrent Witmod/Skydimo-serial work
- Deleted native files: `NZXTHuePlusController.cpp`, `NZXTHuePlusController.h`, `NZXTHuePlusControllerDetect.cpp`, `RGBController_NZXTHuePlus.cpp`, `RGBController_NZXTHuePlus.h`

Physical NZXT Hue+ hardware was not present. No serial port was opened and no
hardware write was executed during this contraction.

## ArcticController

- Rust package: `openrustygb-driver-arctic-rgb-controller`
- Device: Arctic 4-Channel RGB Controller over CH341 USB serial
- Match: USB serial VID `1A86`, PID `7523`; serial configuration `250000` baud, 8 data bits, no parity, 2 stop bits, no flow control; DTR asserted while the controller is open and cleared on shutdown
- Preserved detection handshake: clear pending RX, send `01 02 03 FF 05 FF 02 03 5C 01 FE 01 FE`, wait 100 ms, require the 15-byte identify response command `5C`, then validate both the native XOR and wrapping-add checksums across the 12-byte payload
- Preserved model: LED strip device with four single-LED zones named `LED Strip 0` through `LED Strip 3`, Direct mode value `0`, per-LED color, no save/effects
- Preserved RGB protocol: four RGB triplets in channel order, every `FF` component clamped to `FE`; Rust sends the intended complete 21-byte request. The pinned C++ allocates the 21-byte buffer but mistakenly calls `serial_write(..., sizeof(pointer))`, so the Rust implementation fixes that pointer-size truncation while retaining the protocol-defined packet contents
- Keepalive contract: native timing is retained as a 500 ms period with a 100 ms sleep threshold; the CLI write path is a one-shot actor transaction while the driver exposes the timing constants for long-lived runtime scheduling
- Safety boundary: `probe-arctic-rgb` performs USB-serial enumeration only and does not open a port, assert DTR, run the identify exchange, or write bytes; lighting requires `--confirm-reversible-write`, revalidates a unique endpoint immediately before opening, performs the native identify handshake, and clears DTR on shutdown
- Verification: identify request golden, identify response command/XOR/additive checksum checks, full RGB packet/clamping golden, exact four-color validation, fake-serial transaction ordering, metadata/keepalive checks, strict guard test, focused fmt/Clippy/tests, and app compile check
- Deleted native files: `ArcticController.cpp`, `ArcticController.h`, `ArcticControllerDetect.cpp`, `RGBController_Arctic.cpp`, `RGBController_Arctic.h`

Physical Arctic hardware was not present for this contraction. No serial port was
opened and no hardware write was performed. The family remains release-blocked
by the global hardware-evidence policy until a matching device completes its live test.

## BlinkyTapeController

- Rust package: `openrustygb-driver-blinkytape`
- Device: Blinkinlabs BlinkyTape USB serial LED strip controller
- Exact discovery: USB serial VID `1D50`, PID `605E`; enumeration does not open the port
- Preserved transport: 115200 baud, eight data bits, no parity, one stop bit, no flow control
- Preserved model: LED strip with one manually configurable linear `Addressable RGB Header` zone, `0..512` LEDs, Direct mode value `0`, and per-LED color
- Preserved wire format: RGB byte order, every channel clamped from `FF` to `FE`, followed by one `FF` packet terminator; zero LEDs serialize as the terminator alone
- Safety boundary: `probe-blinkytape` performs enumeration only; `set-blinkytape --confirm-reversible-write <PORT> <RRGGBB...>` requires the exact enumerated port name and revalidates VID/PID immediately before opening
- Verification: RGB/clamp/terminator golden, empty-frame golden, 512-LED boundary, short-write rejection, model-shape test, focused fmt/Clippy/tests, and guarded app path. Whole-app compilation was temporarily blocked by unrelated concurrent Arctic serial integration while `ArcticBackend`/`ArcticCommand` were incomplete.
- Deleted native files: `BlinkyTapeController.cpp`, `BlinkyTapeController.h`, `BlinkyTapeControllerDetect.cpp`, `RGBController_BlinkyTape.cpp`, `RGBController_BlinkyTape.h`

Physical BlinkyTape hardware was not present for this contraction. No serial
port was opened and no hardware write was performed. The family remains release-
blocked by the global hardware-evidence policy until a matching device completes
its live test.

## HYTENexusController

- Rust package: `openrustygb-driver-hyte-nexus`
- Devices: HYTE THICC Q60 (`3402:0400`) and HYTE Nexus Portal NP50 (`3402:0901`) over USB ACM serial at the native nominal 2,000,000 baud (baud is immaterial to the ACM device).
- Preserved startup/read lifecycle: guarded device use performs the native device-info query, firmware query, and all Nexus-channel inventory queries with 50 ms response delays and input clearing. Firmware formatting and the 19-slot attached-device parser retain the native wire layout. The 2.5 s idle keepalive threshold and 1 s check period are exposed for long-lived runtimes.
- Preserved topology: Q60 has four channels, with 42 fixed LCD LEDs on channel 2 and four logo LEDs on channel 3; NP50 has three Nexus channels and six logo LEDs on channel 0. Attached LS10/LS30/FP12/FP12 Duo/FP12 Trio/LN4060/LN70 LED counts are derived from channel inventory. The Q60 9x5 LCD matrix map is retained.
- Preserved Direct streaming: `FF EE 01`, one-based channel, big-endian LED count, reserved zero byte, then GRB triplets. Q60 channel 3 is padded to at least 90 bytes and NP50 channel 2 to exactly the native 750-byte minimum. Rust safely rejects streams larger than the native 750-byte buffer instead of overflowing it.
- Safety boundary: `probe-hyte-nexus` performs VID/PID serial enumeration only and never opens a port or sends the native status queries. `set-hyte-nexus` requires `--confirm-reversible-write`, revalidates the selected endpoint immediately before open, performs native topology discovery, validates the requested channel color count, then sends one reversible Direct frame.
- Verification: detector constants, GRB/header golden, both padding quirks, 19-slot channel parsing, firmware query/version formatting, topology/device names, strict app write guard, focused formatting/tests/Clippy, and app compile check when the shared tree is buildable.
- Deleted native files: `HYTENexusController.cpp`, `HYTENexusController.h`, `HYTENexusControllerDetect.cpp`, `RGBController_HYTENexus.cpp`, `RGBController_HYTENexus.h`.

Physical HYTE Nexus hardware was not present for this contraction. No serial port was opened and no hardware write was performed. The family remains release-blocked by the global hardware-evidence policy until matching hardware completes its live test.

## DMXController

- Rust package: `openrustygb-driver-dmx`
- Device: settings-defined OpenDMX/DMX output over an arbitrary serial port
- Preserved settings detector: `DMXDevices.devices` entries provide `name`, `port`, `keepalive_time`, `red_channel`, `green_channel`, `blue_channel`, and `brightness_channel`; the native detector's unconditional grouping branch is retained, so all configured entries form one controller group and the first entry's port is the output destination. Rust requires complete typed entries instead of carrying stale fields forward when settings are incomplete.
- Preserved serial transport: configured port opened at 250000 baud, 8 data bits, no parity, 2 stop bits, no flow control; RTS is cleared after open for the OpenDMX RS-485 drive enable, each frame begins with a 1 ms serial BREAK, then exactly 513 bytes are written.
- Preserved model: LED strip device named from the single configured device or `DMX Device Group` for multiple entries; one single-LED zone per configured device; Direct mode value `0`, per-LED color, brightness `0..255` with current/default `255`, no effects or save operation.
- Preserved universe mapping: byte zero is DMX start code `00`; configured channels `1..512` receive brightness/R/G/B values and channel `0` disables that component. Later configured entries overwrite earlier values when mappings collide, matching native iteration order. Rust rejects channels above 512 before transport instead of allowing an out-of-bounds write.
- Keepalive contract: the minimum positive configured `keepalive_time` is retained as the refresh delay; the native runtime refreshes after 95% of that interval and sleeps for half the interval. The Rust driver exposes the delay while the CLI command performs one explicit reversible frame.
- Safety boundary: `probe-dmx` parses supplied settings and enumerates serial port names only; it does not open a port, emit BREAK, alter RTS, or write bytes. `set-dmx` requires `--confirm-reversible-write`; no persistent DMX operation is exposed.
- Verification: 513-byte frame/start-code/channel golden, native grouping and first-port behavior, RTS/BREAK/write ordering, channel-bound and short-write rejection, metadata and keepalive checks, strict app settings parser/guard test, focused formatting, strict Clippy, focused tests, and successful `cargo check -p openrustygb` after resolving the DMX frame error type at the app boundary.
- Deleted native files: `DMXControllerDetect.cpp`, `RGBController_DMX.cpp`, `RGBController_DMX.h`

Physical DMX hardware was not present for this contraction. No serial port was
opened and no hardware write was performed. The family remains release-blocked
by the global hardware-evidence policy until a matching device completes its live test.

## DasKeyboardController

- Rust package: `openrustygb-driver-das-keyboard`
- Devices: Das Keyboard Q4 RGB (`24F0:2037`), Q5 RGB (`24F0:2020`), and Q5S RGB (`24F0:209A`)
- Match: interface `1` for every model; Q4 additionally preserves usage page `0001`, usage `0080`; Q5/Q5S preserve the native interface-only match
- Preserved initialization: `EA 02 B0` firmware query with XOR checksum, feature-response assembly/checksum validation, modern transfer first, and the native seven-byte traditional feature-report fallback
- Preserved layouts: firmware IDs `16` and `63` select the native US 7-by-21 matrix; other valid IDs select the native EU 7-by-21 matrix
- Preserved model: one 131-LED keyboard matrix zone with Direct `01`, Flashing `1F`, Breathing `08`, and Spectrum Cycle `14`; key `130` keeps the Q-button color-only packet
- Preserved output: XOR-protected feature reports, native 300 microsecond pacing, seven-byte traditional chunking, key update order `0..130`, and final `EA 03 78 0A` Apply command
- Safety boundary: `probe-das-keyboard` only enumerates exact HID endpoints and does not open hardware or issue the firmware query; lighting requires `--confirm-reversible-write`, validates exactly 131 colors first, and refuses ambiguous endpoints
- Verification: exact detector positives/negatives, modern packet goldens, traditional chunk/checksum goldens, US/EU matrix checks, exact color-count validation, executable read-only probe, guarded app command, focused fmt/Clippy/tests, and app compile check
- Deleted native files: `DasKeyboardController.cpp`, `DasKeyboardController.h`, `DasKeyboardControllerDetect.cpp`, `RGBController_DasKeyboard.cpp`, `RGBController_DasKeyboard.h`

Physical Das Keyboard hardware was not present for this contraction. No hardware
write was performed. The family remains release-blocked by the global hardware-
evidence policy until a matching device completes its live test.

## GameSirController

- Rust package: `openrustygb-driver-gamesir-nova-lite-2`
- Device: GameSir Nova 2 Lite
- Exact match: VID `3537`, PID `100F`, interface `2`, usage page `FF7A`, usage `0001`
- Preserved model: gamepad, Static mode value `FFFF`, one Controller zone, one Main LED, per-LED color
- Preserved output: one 64-byte HID report beginning `05 08 0A 01 03 RR GG BB 00 CC`
- Checksum: low byte of the sum of bytes 0 through 8
- Verification: exact-match rejection tests, packet golden, checksum wrap, short-write rejection, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `GameSirController.cpp`, `GameSirController.h`, `GameSirControllerDetect.cpp`, `RGBController_GameSir.cpp`, `RGBController_GameSir.h`

Physical GameSir hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## FaustusController

- Rust package: `openrustygb-driver-faustus-keyboard`
- Device: ASUS TUF Laptop Keyboard using the Linux Faustus sysfs driver
- Exact match: all six attributes beneath `/sys/devices/platform/faustus/kbbl`: `kbbl_red`, `kbbl_green`, `kbbl_blue`, `kbbl_mode`, `kbbl_flags`, and `kbbl_set`
- Preserved model: laptop, Static, Breathing, Color Cycle, and Strobe modes, one Keyboard Backlight zone, and one Keyboard Backlight LED
- Preserved mode values: Static `0`, Breathing `1`, Color Cycle `2`, Strobe `3`; Breathing and Color Cycle expose speed `0..2` with default `1`
- Preserved output: lowercase hexadecimal RGB and mode values, flags `2a`, followed by commit value `2`
- Verification: exact six-file detection test, output-value golden, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `RGBController_Faustus_Linux.cpp`, `RGBController_Faustus_Linux.h`

Physical Faustus hardware and its Linux sysfs interface were not present for
this contraction. The family remains release-blocked by the global
hardware-evidence policy until a matching device completes its live test.

## LexipMouseController

- Rust package: `openrustygb-driver-lexip-np93-alpha`
- Device: Lexip NP93 Alpha gaming mouse
- Exact match: VID `04D8`, PID `FD0A`, interface `0`, usage page `0001`, usage `0002`
- Preserved model: mouse, Direct mode value `0`, one Mouse zone, one LED named LED 1, per-LED direct color
- Preserved output: one 64-byte HID report beginning `00 24 01 RR GG BB 00 64 80`
- Verification: exact-match rejection tests, packet golden, short-write rejection, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `LexipMouseController.cpp`, `LexipMouseController.h`, `LexipMouseControllerDetect.cpp`, `RGBController_LexipMouse.cpp`, `RGBController_LexipMouse.h`

Physical Lexip hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## N5312AController

- Rust package: `openrustygb-driver-n5312a-mouse`
- Device: N5312A USB optical mouse controller, including identified ANT Esports KM540 and Marvo M115 devices
- Exact match: VID `4E53`, PID `5406`, interface `1`, usage page `FF01`, usage `0001`
- Preserved model: mouse with Direct, Breathing, Single Breath, and Off modes, one Mouse zone, and one LED
- Preserved controls: brightness `10..100`; Breathing and Single Breath speed `1..10`
- Preserved output: initialization feature report `07 A0`, color report `07 0B 01 RR GG BB`, then mode report `07 0A MM 01 01 01 SS BB`, all padded to 8 bytes
- Verification: exact-match rejection tests, initialization and mode packet goldens, range rejection, forced-black Off behavior, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `N5312AController.cpp`, `N5312AController.h`, `N5312AControllerDetect.cpp`, `RGBController_N5312A.cpp`, `RGBController_N5312A.h`

Physical N5312A hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## PatriotViperMouseController

- Rust package: `openrustygb-driver-patriot-viper-v550`
- Device: Patriot Viper V550 mouse
- Exact match: VID `0C45`, PID `7E18`, interface `2`, usage page `FF18`, usage `0001`
- Preserved model: mouse with Direct mode value `1`, Left and Right three-LED zones, and one Mousewheel LED
- Preserved initialization: the original 64-byte feature report sent when the controller opens
- Preserved output: seven 64-byte feature reports in LED order with `01 13 II FF RR GG BB` and the original XOR parity adjustment in byte 63
- Verification: exact-match rejection tests, initialization golden, per-LED packet and checksum tests, seven-report ordering test, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `PatriotViperMouseController.cpp`, `PatriotViperMouseController.h`, `PatriotViperMouseControllerDetect.cpp`, `RGBController_PatriotViperMouse.cpp`, `RGBController_PatriotViperMouse.h`

Physical Viper V550 hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## DreamCheekyController

- Rust package: `openrustygb-driver-dream-cheeky-webmail-notifier`
- Device: Dream Cheeky Webmail Notifier
- Match: VID `1D34`, PID `0004`; the native detector accepts any interface and usage
- Preserved model: accessory with Direct mode value `0`, one LED zone, and one LED
- Preserved initialization: four byte-exact 9-byte output reports in their original order
- Preserved output: one 9-byte color report with each 8-bit channel shifted to `0..63` and input `255` mapped to device maximum `64`
- Verification: flexible-match tests, initialization goldens, scaling boundary and packet tests, short-write rejection, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `DreamCheekyController.cpp`, `DreamCheekyController.h`, `DreamCheekyControllerDetect.cpp`, `RGBController_DreamCheeky.cpp`, `RGBController_DreamCheeky.h`

Physical Dream Cheeky hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## NvidiaESAController

- Rust package: `openrustygb-driver-nvidia-esa-xps-730x`
- Device: NVIDIA ESA lighting in the Dell XPS 730x
- Match: VID `0955`, PID `000A`, usage page `FFDE`, usage `0002`; the native detector accepts any interface
- Preserved model: case with Static mode value `0`, five single-LED zones named Front Drive Bays, Front USB, Rear, Internal, and Front Audio
- Preserved output: commands `42..46` followed by inverted 4-bit RGB channels, one 4-byte output report per zone
- Verification: flexible-match tests, inverse-channel boundaries, zone packet golden, five-command ordering, short-write rejection, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `NvidiaESAController.cpp`, `NvidiaESAController.h`, `NvidiaESAControllerDetect.cpp`, `RGBController_NvidiaESA.cpp`, `RGBController_NvidiaESA.h`

Physical NVIDIA ESA hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## MadCatzCyborgController

- Rust package: `openrustygb-driver-madcatz-cyborg-light`
- Device: MadCatz Cyborg Gaming Light
- Match: VID `06A3`, PID `0DC5`; the native detector accepts any interface and usage
- Preserved model: accessory with Direct mode value `0`, brightness `0..100`, one Cyborg zone, and one LED
- Preserved output: feature reports `A1 00` to enable, `A6 00 II` for clamped intensity, and `A2 00 RR GG BB 00 00 00 00` for color
- Verification: flexible-match test, mixed-size packet and ordering golden, brightness clamp boundaries, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `MadCatzCyborgController.cpp`, `MadCatzCyborgController.h`, `MadCatzCyborgControllerDetect.cpp`, `RGBController_MadCatzCyborg.cpp`, `RGBController_MadCatzCyborg.h`

Physical MadCatz hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## ThingMController

- Rust package: `openrustygb-driver-thingm-blink1-mk2`
- Device: ThingM blink(1) mk2
- Match: VID `27B8`, PID `01ED`, usage page `FF00`, usage `0001`; the native detector accepts any interface
- Preserved model: LED strip with Off value `0`, Direct value `1`, Fade value `2`, one `blink(1) mk2` zone, and LEDs A and B
- Preserved output: one 9-byte feature report per LED with command `01 63`, RGB, the low 16 bits of fade speed in big-endian order, LED ID, and a trailing zero
- Preserved mode behavior: Off forces both LEDs black, Direct forces zero speed, Fade applies the requested speed, and every mode update writes LED A before LED B
- Verification: flexible-interface and exact-usage tests, packet and speed goldens, mode-semantics test, two-LED ordering test, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `BlinkController.cpp`, `BlinkController.h`, `RGBController_BlinkController.cpp`, `RGBController_BlinkController.h`, `ThingMControllerDetect.cpp`

Physical ThingM hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## MSI3ZoneController

- Rust package: `openrustygb-driver-msi-3-zone-keyboard`
- Device: MSI/SteelSeries 3-Zone laptop keyboard
- Match: VID `1770`, PID `FF00`; the native detector accepts any interface and usage
- Preserved model: laptop with Direct mode value `0`, a three-LED Keyboard zone, a one-LED Aux zone, and the original four LED names
- Preserved output: seven 8-byte feature reports with prefix `01 02 40`, zone IDs `1..7`, RGB, and suffix `EC`
- Preserved ordering: keyboard Left, Middle, Right, then Aux; native report IDs `4..7` all reuse the Aux color
- Verification: flexible-match test, packet and Aux-reuse goldens, seven-report ordering test, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `MSI3ZoneController.cpp`, `MSI3ZoneController.h`, `MSI3ZoneControllerDetect.cpp`, `RGBController_MSI3Zone.cpp`, `RGBController_MSI3Zone.h`

Physical MSI 3-Zone hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## NZXTKrakenController

- Rust package: `openrustygb-driver-nzxt-kraken`
- Devices: NZXT Kraken X2 (`1E71:170E`) and Kraken M2 (`1E71:1715`) HID families; native detector matches VID/PID without interface/usage restrictions.
- Preserved constructor lifecycle: guarded opens perform the same blocking 64-byte HID input status read before any lighting write. The status parser retains liquid temperature bytes `1..2`, big-endian fan RPM bytes `3..4`, pump RPM bytes `5..6`, and firmware `major.minor.patch` from offsets `0B`, `0C..0D`, `0E`.
- Preserved topology/model: cooler device, one single `Logo` LED plus eight linear `Ring` LEDs, native description `NZXT Kraken X42/X52/X62/X72/M22`, Direct plus Fading, Spectrum Cycle, Marquee, Cover Marquee, Alternating, Pulse, Breathing, Thai Chi, Water Cooler, Loading, and Wings modes with native `0..4` speed range where applicable.
- Preserved 64-byte lighting protocol: header `02 4C`, channel in byte 2 (`sync=0`, `logo=1`, `ring=2`), left-direction bit `0x10`, mode byte 3, speed plus three-bit color-sequence index in byte 4, and RGB triplets beginning at byte 5. Native logo/sync first-color red/green swap is retained; ring colors are not swapped.
- Preserved update behavior: Direct is emitted as separate logo and ring updates matching native zone handling. The driver also exposes low-level native channel effects and logo-supported-mode classification so higher-level runtimes can retain the upstream sync-vs-logo/ring decision tree.
- Safety boundary: `probe-nzxt-kraken` performs HID metadata enumeration only and does not open a device, consume the status report, or write lighting data. `set-nzxt-kraken-direct` and `set-nzxt-kraken-effect` require `--confirm-reversible-write`, re-enumerate a unique matching endpoint immediately before opening, and expose no save/persistent operation.
- Verification: both detector IDs, status-offset golden, 64-byte effect header/direction/sequence golden, logo swap and ring non-swap, direct logo/ring split, topology/mode order, focused rustfmt, strict Clippy, focused tests, app guard coverage, xtask ledger, and native deletion.
- Deleted native files: `NZXTKrakenController.cpp`, `NZXTKrakenController.h`, `NZXTKrakenControllerDetect.cpp`, `RGBController_NZXTKraken.cpp`, `RGBController_NZXTKraken.h`.

Physical Kraken hardware was not present for this contraction. No HID endpoint was
opened and no status or lighting report was read/written during validation.

## NZXTMouseController

- Rust package: `openrustygb-driver-nzxt-lift-mouse`
- Device: NZXT Lift mouse
- Exact match: VID `1E71`, PID `2100`, interface `0`, usage page `FFCA`, usage `0001`
- Preserved model: mouse with Direct mode value `FFFF`, Left and Right three-LED zones, and six original LED names
- Preserved firmware handshake: exact 64-byte `43 81 00 01` request, input filtering until response `43 86`, and version bytes at offsets `3..5`
- Preserved output: one 64-byte `43 AE` direct report with the native LED order `2, 1, 0, 3, 4, 5` and color offsets `25, 29, 33, 37, 41, 45`
- Verification: exact-match rejection tests, firmware request and response-filtering golden, direct packet mapping golden, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `NZXTMouseController.cpp`, `NZXTMouseController.h`, `NZXTMouseControllerDetect.cpp`, `RGBController_NZXTMouse.cpp`, `RGBController_NZXTMouse.h`

Physical NZXT Lift hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## AsusMonitorController

- Rust package: `openrustygb-driver-asus-monitor`
- Devices: ASUS ROG STRIX XG27AQDMG and XG27UCG, ASUS ROG SWIFT PG32UCDM and PG32UCDMR
- Exact matches: VID `0B05`, product IDs `1BA3`, `1BB4`, `1B2B`, and `1C9B`, interface `1`, usage page `FF72`, usage `00A1`
- Preserved model: monitor with Direct mode value `0`, one dynamic Monitor zone, and LED names generated from the queried device count
- Preserved discovery: exact 65-byte `EC B0` output request and LED count from input byte 32, including the native zero count on an empty read
- Preserved initialization: exact 65-byte `EC 35` report with bytes 5 and 8 set to `FF` and `01`
- Preserved output: dynamic `EC 40 84` per-LED RGB report with the LED count at byte 4 and RGB data starting at byte 5
- Verification: four-model exact-match tests, query and initialization goldens, dynamic direct-packet golden, overflow rejection, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `AsusMonitorController.cpp`, `AsusMonitorController.h`, `AsusMonitorControllerDetect.cpp`, `RGBController_AsusMonitor.cpp`, `RGBController_AsusMonitor.h`

Physical supported ASUS monitor hardware was not present for this contraction.
The family remains release-blocked by the global hardware-evidence policy until
a matching device completes its live test.

## TecknetController

- Rust package: `openrustygb-driver-tecknet-m008`
- Device: Tecknet M008 mouse
- Match: VID `04D9`, PID `FC05`, usage page `FFA0`, usage `0001`; the native detector accepts any interface
- Preserved model: mouse with Direct value `0`, Off value `FF`, Breathing value `1`, one Logo zone, and one Logo LED
- Preserved output: 16-byte feature report beginning `02 04`, inverted RGB channels, brightness at byte 5, and the native breathing speed table `00 06 03 01` at byte 6
- Safety correction: Off emits the intended zero-brightness, zero-speed report without indexing a two-row native table with mode value `FF`
- Verification: flexible-interface matcher test, inverted RGB packet golden, complete breathing-speed table test, safe Off test, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `TecknetController.cpp`, `TecknetController.h`, `TecknetControllerDetect.cpp`, `RGBController_Tecknet.cpp`, `RGBController_Tecknet.h`

Physical Tecknet hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## HyperXMousematController

- Rust package: `openrustygb-driver-hyperx-mousemat`
- Devices: HyperX Fury Ultra, HyperX Pulsefire Mat, and HyperX Pulsefire Mat RGB Mouse Pad XL
- Exact matches: Fury Ultra VID `0951`, PID `1705`, interface `0`; Pulsefire Mat VID `03F0`, PID `0F8D`, interface `1`, usage `FF90:FF00`; XL VID `0951`, PID `1741`, with the native Windows interface `1`/usage `FF90:FF00` and non-Windows interface `0`/usage `000C:0001` split
- Preserved model: Direct mode value `FFFF`; 15-LED Underglow plus five-LED Strip zones for standard devices, and a two-LED Underglow zone for the XL
- Preserved output: one 65-byte `00 04 F2` profile-selection feature report followed by two 65-byte reports containing 16 `81 RR GG BB` slots each
- Preserved lifecycle contract: the native 50 ms direct-mode refresh interval is exported for the long-running controller host
- Safety correction: the two or 20 model colors are zero-padded to the protocol's 32 slots instead of reproducing the native out-of-bounds reads
- Verification: all platform-specific matcher tests, three-report packet goldens, unused-slot padding tests, exact color-count and model-shape tests, executable read-only probe, workspace Clippy and tests
- Deleted native files: `HyperXMousematController.cpp`, `HyperXMousematController.h`, `HyperXMousematControllerDetect.cpp`, `RGBController_HyperXMousemat.cpp`, `RGBController_HyperXMousemat.h`

Physical supported HyperX mousemat hardware was not present for this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a matching device completes its live test.

## HyperXMicrophoneController

- Rust package: `openrustygb-driver-hyperx-microphone`
- Devices: HyperX Quadcast S (Kingston `0951:171F`; HP `03F0:0F8B`, `068C`, `0294`, `028C`, `048C`, `0D8B`) and HyperX DuoCast (`03F0:098C`), interface `0`
- Preserved model: microphone with one `Microphone` zone and two LEDs named `Top` and `Bottom`
- Preserved direct output: 65-byte feature report with two `81 RR GG BB` slots, followed after the native 15 ms delay by register `F2` with parameters `00 01`
- Preserved lifecycle contract: the native direct-mode keepalive interval is exported as 50 ms for long-running hosts
- Preserved save protocol: packetized eight-frame persistent sequence (`53`, color packets, `02`, `23`, EOT marker `28 ... AA 55`, `02`, then direct color); serializer is retained for parity but no app command exposes persistent writes
- App integration: read-only `probe-hyperx-microphone` plus guarded reversible `set-hyperx-microphone --confirm-reversible-write <TOP> <BOTTOM>`
- Verification: all eight VID/PID matcher cases plus interface rejection, byte-exact direct report golden, one-frame persistent-save sequence golden, model-shape test, executable read-only probe, scoped Clippy/tests
- Deleted native files: `HyperXMicrophoneController.cpp`, `HyperXMicrophoneController.h`, `HyperXMicrophoneControllerDetect.cpp`, `RGBController_HyperXMicrophone.cpp`, `RGBController_HyperXMicrophone.h`

Physical supported HyperX microphone hardware was not present for this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a matching device completes its live test. On Linux, upstream used
the libusb hidapi backend because the Quadcast S interface descriptor is malformed;
the shared Rust HID transport currently uses native udev, so Linux live parity for
that malformed interface remains a transport-level blocker.

## HPOmen30LController

- Rust package: `openrustygb-driver-hp-omen-30l`
- Device: HP Omen 30L motherboard lighting controller
- Match: VID `103C`, PID `84FD`; the native detector does not constrain interface, usage page, or usage
- Preserved model: seven single-LED zones for the Omen logo, light bar, front fan, CPU cooler, and three front fans
- Preserved modes: Direct, Static, Off, Breathing, Color Cycle, Blinking, Wave, and Radial; brightness `0..100`; effect speed `1..3`; one to six effect colors except Wave, which requires six
- Preserved output: one 58-byte HID output per zone for Direct, Static, and Off; one output per zone and effect color for hardware effects; version `12`, powered-on state `01`, custom theme `00`, exact RGB/RGBA zone offsets, one-based zone and color indexes, and original mode/type values
- Safety boundary: Direct uses `--confirm-reversible-write`; Static, Off, and hardware effects use `--confirm-persistent-write` because the packets select the powered-on hardware state
- Safety correction: settings and color counts are validated, every unused packet byte is zero, ambiguous endpoint matches are refused, and every 58-byte HID write must be accepted in full
- Verification: unconstrained-interface matcher negatives, Direct/Static zone-offset goldens, effect zone/color ordering, Off and range checks, short-write rejection, model metadata, executable read-only probe, guarded reversible and persistent commands, workspace Clippy and tests
- Deleted native files: `HPOmen30LControllerDetect.cpp`, `HPOmen30LController.cpp`, `HPOmen30LController.h`, `RGBController_HPOmen30L.cpp`, `RGBController_HPOmen30L.h`

Physical HP Omen 30L hardware was not present for this contraction. The
read-only probe found no matching endpoint and opened no device. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## LegoDimensionsToypadBaseController

- Rust package: `openrustygb-driver-lego-dimensions-toypad`
- Device: Lego Dimensions Toypad Base
- Match: VID `0E6F`, PID `0241`; the native detector accepts any interface and usage
- Preserved model: LED strip with Center, Left, and Right single-LED zones; Direct, Flash value `C3`, and Fade value `C2` modes; effect speed range `0..255` with default `127`
- Preserved initialization: exact 32-byte activation report containing the native `(c) LEGO 2014` payload and checksum `F7`
- Preserved direct output: Center, Left, and Right 32-byte reports in order, with zone values `1..3`, `55 06 C0 02` command bytes, RGB, and wrapping checksum
- Preserved effects: all-zone Flash and Fade reports with native timing, pulse count, RGB positions, and wrapping checksums
- Verification: product-only matcher test, activation/direct/Flash/Fade packet goldens, zone-order and checksum tests, model-shape test, executable read-only probe, workspace Clippy and tests
- Deleted native files: `LegoDimensionsToypadBaseController.cpp`, `LegoDimensionsToypadBaseController.h`, `LegoDimensionsToypadBaseControllerDetect.cpp`, `RGBController_LegoDimensionsToypadBase.cpp`, `RGBController_LegoDimensionsToypadBase.h`

Physical Lego Dimensions Toypad Base hardware was not present for this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a matching device completes its live test.

## AOCMousematController

- Rust package: `openrustygb-driver-aoc-amm700-mousemat`
- Device: AOC AGON AMM700
- Exact match: VID `3938`, PID `1162`, interface `1`, usage page and usage `FF19`
- Preserved model: one Mousemat LED; Direct, Spectrum Cycle, Breathing, Flashing, Wave, and Rainbow Wave modes with brightness `0..3`, inverse speed range `3..1`, and direction support
- Preserved output: exact 32-byte feature report with mode, brightness, speed, direction, RGB, and all native constant bytes; random Breathing and Flashing protocol variants remain selectable
- Verification: exact matcher rejection tests, direct/effect packet goldens, settings bounds, model-shape test, executable read-only probe and guarded mode command, workspace Clippy and tests
- Deleted native files: `AOCMousematController.cpp`, `AOCMousematController.h`, `AOCMousematControllerDetect.cpp`, `RGBController_AOCMousemat.cpp`, `RGBController_AOCMousemat.h`

Physical AOC AMM700 hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## GigabyteAorusMouseController

- Rust package: `openrustygb-driver-gigabyte-aorus-m2`
- Device: Gigabyte Aorus M2 mouse
- Exact match: VID `1044`, PID `7A40`, interface `3`, usage page `FF01`, usage `0001`
- Preserved model: one Mouse LED; Direct, Static, Breathing, Spectrum Cycle, Flashing, Double Flash, and Off modes; brightness `0..100`; inverse speed range `22..0` with default `11`
- Preserved output: exact eight-byte `CD` direct-color and `CC` hardware-mode feature reports
- Preserved behavior: Direct mode first sends the native Static hardware packet to apply brightness and then sends the Direct RGB packet; Off emits Static with black and zero brightness
- Verification: exact matcher rejection tests, direct and mode packet goldens, Direct brightness and Off tests, bounds and model-shape tests, executable read-only probe and guarded mode command, workspace Clippy and tests
- Deleted native files: `GigabyteAorusMouseController.cpp`, `GigabyteAorusMouseController.h`, `GigabyteAorusMouseControllerDetect.cpp`, `RGBController_GigabyteAorusMouse.cpp`, `RGBController_GigabyteAorusMouse.h`

Physical Gigabyte Aorus M2 hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## DarkProject

- Rust package: `openrustygb-driver-dark-project-kd3b-v2`
- Device: Dark Project KD3B V2 keyboard
- Exact match: VID `195D`, PID `2061`, interface `2`, usage page `FFC2`, usage `0004`
- Preserved model: 87-key ANSI keyboard, one Keyboard matrix zone with the native 6x18 map, and Direct mode value `1`
- Preserved output: exact two 256-byte reports with headers `08 07 00 00 00` and `08 07 00 01 00`; the native 87-entry packet map places red and green in the first report and blue in the second
- Safety correction: each transaction requires all 87 key colors, preserving a complete frame instead of reproducing the native single-LED method's incorrect remap to the first packet slot
- Verification: exact matcher rejection tests, dual-report packet and channel-split goldens, color-count, matrix-map and model-shape tests, executable read-only probe and guarded per-key command, workspace Clippy and tests
- Deleted native files: `DarkProjectControllerDetect.cpp`, `DarkProjectKeyboardController.cpp`, `DarkProjectKeyboardController.h`, `RGBController_DarkProjectKeyboard.cpp`, `RGBController_DarkProjectKeyboard.h`

Physical Dark Project KD3B V2 hardware was not present for this contraction.
The family remains release-blocked by the global hardware-evidence policy until
a matching device completes its live test.

## StreamDeckController

- Rust package: `openrustygb-driver-elgato-stream-deck-mk2`
- Device: Elgato Stream Deck MK.2
- Match: VID `0FD9`, PID `0080`, interface `0`; the native detector does not constrain HID usage
- Preserved model: 15 buttons in one 3x5 Button Matrix zone with Direct per-button color mode value `0`
- Preserved output: each button color is encoded as a 72x72 RGB JPEG at quality 95 and placed in a zero-padded 1024-byte `02 07` report with the button index and little-endian JPEG length
- Preserved feature reports: 32-byte `03 08` brightness and `03 02` reset reports
- Safety correction: oversized JPEGs are rejected instead of advertising the full length while silently truncating the payload; all 15 output reports accept either the full buffer or Windows' report-ID-excluded completion length and reject anything shorter
- Verification: product/interface matcher tests, JPEG framing and padding tests, complete frame-order test, exact feature-report tests, matrix and model-shape tests, executable read-only probe and guarded per-button command, workspace Clippy and tests
- Deleted native files: `ElgatoStreamDeckController.cpp`, `ElgatoStreamDeckController.h`, `ElgatoStreamDeckControllerDetect.cpp`, `RGBController_ElgatoStreamDeck.cpp`, `RGBController_ElgatoStreamDeck.h`

Physical Elgato Stream Deck MK.2 hardware was not present for this contraction.
The family remains release-blocked by the global hardware-evidence policy until
a matching device completes its live test.

## AresonController

- Rust package: `openrustygb-driver-areson-mice`
- Devices: ZET GAMING Edge Air Pro and Elit wired/wireless variants, plus Redragon M914 NIX wired/wireless
- Exact matches: VID `25A7`; PIDs `FA3F`, `FA40`, `FA48`, `FA49`, `FA7B`, and `FA7C`; interface `1`; usage `FF02:0002`
- Preserved model: one Mouse LED; Static, Rainbow Wave, Breathing, Spectrum Cycle, Single Color Wave, Colorful Breathing, and Off modes; brightness and speed ranges `1..10`
- Preserved output: exact 17-byte `08 07` feature report, mode-specific high/low speed tables, ten-level brightness table, wrapping `55` checksum across mode through brightness, and `4A` terminator
- Preserved mode behavior: modes without user colors encode black, Static ignores speed, and Off encodes black with zero speed and brightness
- Safety correction: mode-dependent settings are validated before indexing the native one-based tables
- Verification: all six exact matcher tests, Static/Rainbow/Off packet goldens, speed and brightness bounds, model-shape tests, executable read-only probe and guarded hardware-mode command, workspace Clippy and tests
- Deleted native files: `AresonController.cpp`, `AresonController.h`, `AresonControllerDetect.cpp`, `RGBController_Areson.cpp`, `RGBController_Areson.h`

Physical supported Areson mouse hardware was not present for this contraction.
The family remains release-blocked by the global hardware-evidence policy until
a matching device completes its live test.

## SayoDeviceController

- Rust package: `openrustygb-driver-sayodevice-e1`
- Device: SayoDevice E1 knob
- Match: VID `8089`, PID `0007`, usage `FF11:0002`; the native detector does not constrain interface
- Preserved model: one Underglow LED; Direct, Breathing, Wave, Switch, and Blink modes; animation speed `0..3`; optional loop-table random color; explicit manual save
- Preserved output: exact zero-padded 64-byte `21 12` reports, little-endian 16-bit word-sum checksum, 27-byte lighting payload, packed inverse speed/color/mode byte, and six-byte persistent-save payload
- Preserved lifecycle: every output accepts the Windows report-ID-excluded completion length, rejects shorter writes, and then non-blockingly drains all pending 64-byte input reports
- Safety correction: the Rust model exposes the intended single LED instead of reproducing the native setup loop's duplicate LED entry; persistent save requires a separate explicit confirmation flag
- Verification: product/usage matcher tests, Direct/Breathing/save packet goldens, checksum, speed inversion and bounds tests, pending-input drain test, model-shape test, executable read-only probe and guarded mode/save commands, workspace Clippy and tests
- Deleted native files: `SayoDeviceController.cpp`, `SayoDeviceController.h`, `SayoDeviceControllerDetect.cpp`, `RGBController_SayoDevice.cpp`, `RGBController_SayoDevice.h`

Physical SayoDevice E1 hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## ZalmanZSyncController

- Rust package: `openrustygb-driver-zalman-z-sync`
- Device: Zalman Z Sync HID controller, exact native VID/PID `1C57:7ED0`, with no interface/usage restriction in the pinned detector.
- Preserved constructor lifecycle: guarded opens send the 65-byte firmware request (`00 02 ...`) and perform the paired 17-byte HID input read before exposing lighting. Firmware keeps the native legacy fallback to `0.7.1` when response byte 3 is below 112; otherwise it formats `byte2.high-nibble.low-nibble` from byte 3.
- Preserved topology: eight manually configurable addressable RGB headers, each `0..40` LEDs, linear by default; Direct mode remains whole-device/per-LED while all native hardware effects are represented (Rainbow Wave, Color Shift, Color Pulse, Color Wave, Static, Temperature, Visor, Marquee, Blink, Sequential, Rainbow).
- Preserved request/response transport: every 65-byte command is followed by a 17-byte input read. Direct mode sends software port-state, planar red/green/blue packets, then commit. Hardware effects send reset, begin, hardware port-state, effect configuration, then commit.
- Preserved packet constants and semantics: direct `0x32`, commit `0x33`, begin `0x34`, effect config `0x35`, reset `0x37`, port-state `0x38`; effect config stores LED count, mode, speed (`0..2`), right-direction flag, random-color flag, and up to three RGB colors at the native offsets.
- Keepalive contract: upstream commits whenever more than one second has elapsed since the last commit and polls once per second. The Rust driver exposes both one-second timing constants; the CLI performs one explicit reversible transaction rather than starting a long-lived keepalive thread.
- Safety boundary: `probe-zalman-z-sync` performs HID metadata enumeration only and does not open the endpoint or send the firmware query. `set-zalman-z-sync-direct` and `set-zalman-z-sync-effect` require `--confirm-reversible-write`, revalidate a unique matching endpoint immediately before opening, and expose no persistent/save operation.
- Verification: detector identity, planar direct packet golden, empty-direct behavior, effect ordering/fields golden, firmware fallback rule, topology/keepalive metadata, strict app guard, focused formatting, strict Clippy, focused tests, xtask ledger, and native deletion.
- Deleted native files: `ZalmanZSyncController.cpp`, `ZalmanZSyncController.h`, `ZalmanZSyncControllerDetect.cpp`, `RGBController_ZalmanZSync.cpp`, `RGBController_ZalmanZSync.h`.

Physical Zalman Z Sync hardware was not present for this contraction. No HID
endpoint was opened and no firmware/lighting request was sent during validation.

## WushiController

- Rust package: `openrustygb-driver-wushi-l50`
- Device: JSAUX RGB Docking Station / Wushi L50
- Match: VID `306F`, PID `1234`; the native detector does not constrain interface or usage
- Preserved model: four Dock zones; Direct, Breathing, Rainbow Wave, Spectrum Cycle, Race Cycle, and Stacking modes; brightness `1..2`, speed `1..4`, and left/right direction where supported
- Preserved output: zero-padded 65-byte feature report with command `16`, effect, speed, brightness, four RGB triplets, and direction flags
- Preserved platform framing: Windows prepends report ID `CC` and shifts the command by one byte; non-Windows platforms place command `16` at byte zero
- Preserved mode defaults: Breathing uses its selected color in zone 1 and native white defaults elsewhere; firmware-generated effects use white defaults; unsupported speed, brightness, and direction controls are ignored exactly by mode
- Safety correction: mode-dependent speed and brightness values are validated before report construction
- Verification: product-only matcher tests, platform-specific Direct packet tests, effect/default/direction packet tests, settings bounds and model-shape tests, executable read-only probe and guarded hardware-mode command, workspace Clippy and tests
- Deleted native files: `WushiL50USBController.cpp`, `WushiL50USBController.h`, `WushiL50USBDetect.cpp`, `RGBController_WushiL50USB.cpp`, `RGBController_WushiL50USB.h`

Physical JSAUX RGB Docking Station hardware was not present for this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a matching device completes its live test.

## RedragonController

- Rust package: `openrustygb-driver-redragon-mice`
- Devices: Redragon M711 Cobra, M715 Dagger, M716 Inquisitor, M908 Impact, M602 Griffin, M808 Storm, M801 Sniper, M810 Taipan, M987 Reaping, M921 Azzinoth, and M711-FPS-1 Cobra FPS
- Exact matches: VID `04D9`; PIDs `FC30`, `FC39`, `FC3A`, `FC4D`, `FC38`, `FC5F`, `FC58`, `FA7E`, `FC69`, `FC40`, and `FC62`; interface `2`; usage page `FFA0`; the native detector does not constrain usage
- Preserved model: one Mouse LED; Static, Wave, Breathing, Rainbow, and Flashing modes, plus the native random-color Breathing variant
- Preserved lifecycle: opening a device selects profile zero at address `002C` and applies it before accepting lighting commands
- Preserved output: exact zero-padded 16-byte feature reports with report ID `02`; little-endian addresses; color/mode data at byte eight; and the `F1 02 04` apply report after each change
- Preserved mode behavior: hardware effects encode the native always-on flag and speed zero; Rainbow exposes no user color while the remaining displayed effects retain per-LED color
- Verification: all eleven product/interface/usage-page matcher tests, initialization and apply packet goldens, color and hardware-mode packet goldens, model-shape tests, executable read-only probe and guarded hardware-mode command, workspace Clippy and tests
- Deleted native files: `RedragonControllerDetect.cpp`, `RedragonMouseController.cpp`, `RedragonMouseController.h`, `RGBController_RedragonMouse.cpp`, `RGBController_RedragonMouse.h`

Physical supported Redragon mouse hardware was not present for this contraction.
The family remains release-blocked by the global hardware-evidence policy until
a matching device completes its live test.

## GigabyteAorusPCCaseController

- Rust package: `openrustygb-driver-gigabyte-aorus-c300-glass`
- Device: Gigabyte AORUS C300 GLASS
- Match: VID `1044`, PID `7A30`, interface `0`, usage `FF01:0001`
- Preserved model: one Case LED; Custom, Off, Breathing, Spectrum Cycle, Flashing, and Double Flashing modes; brightness `0..9`; inverse speed range `10..6`
- Preserved output: three exact 9-byte feature reports in native order—`C8` color, `C9` hardware mode, and `B6` commit
- Preserved mode normalization: Custom forces normal speed `9`; Off sends black using Custom mode with brightness and speed `10`; Breathing forces maximum brightness `9`; Spectrum Cycle forces red and maximum brightness; flashing modes scale brightness by ten
- Safety correction: mode-dependent brightness and speed values are validated before packet construction
- Verification: exact endpoint matcher tests, Custom/Off/Spectrum/Double Flashing packet goldens, three-report ordering test, settings bounds and model-shape tests, executable read-only probe and guarded hardware-mode command, workspace Clippy and tests
- Deleted native files: `GigabyteAorusPCCaseController.cpp`, `GigabyteAorusPCCaseController.h`, `GigabyteAorusPCCaseControllerDetect.cpp`, `RGBController_GigabyteAorusPCCase.cpp`, `RGBController_GigabyteAorusPCCase.h`

Physical Gigabyte AORUS C300 GLASS hardware was not present for this contraction.
The family remains release-blocked by the global hardware-evidence policy until
a matching device completes its live test.

## GigabyteAorusCPUCoolerController

- Rust package: `openrustygb-driver-gigabyte-aorus-atc800`
- Device: Gigabyte AORUS ATC800 CPU cooler
- Match: VID `1044`, PID `7A42`, interface `0`, usage `FF01:0001`
- Preserved model: two single-LED zones in native order (`Fan`, `Top`); Custom, Off, Flashing, Double Flashing, Breathing, Gradient, Color Shift, Rainbow Wave, Radiate, Rainbow Loop, Tricolor, and Spectrum Cycle; speed `0..5` (default `2`) and brightness `0..5` (default `5`) where exposed upstream
- Preserved feature protocol: exact 9-byte feature reports for temperature/RPM-indicator disable (`BE...CC`), mode selection (`C9`), top color (`BC`/`CD`), four fan/palette pairs (`B0..B3`), and commit (`B6`), including the native per-mode report order, zone bytes, whole-device Color Shift/Radiate behavior, and Rainbow Loop's raw logical-zone byte quirk; upstream contains no inter-report sleep, so Rust adds no pacing delay
- Safety correction: Color Shift accepts the native `2..8` palette range but deterministically zero-fills unused protocol color slots instead of reproducing the C++ stack-uninitialized bytes; all mode-specific ranges and color counts are validated before opening hardware
- App integration: `probe-aorus-atc800` performs HID enumeration only and never opens the device; `set-aorus-atc800 --confirm-persistent-write <fan|top|both> <mode> <brightness> <speed> [RRGGBB...]` requires explicit persistent-write confirmation because every upstream ATC800 mode is marked automatic-save
- Verification: exact endpoint matcher negatives, feature-report goldens for Off/Custom/Gradient/Color Shift/Radiate/Tricolor/Spectrum, zone and whole-device behavior, deterministic padding, settings/model validation, transport ordering, focused format/tests/strict Clippy, and an enumeration-only app probe path; executable app validation is temporarily blocked by a concurrent unfinished Keychron migration
- Deleted native files: `ATC800Controller.cpp`, `ATC800Controller.h`, `GigabyteAorusCPUCoolerControllerDetect.cpp`, `RGBController_AorusATC800.cpp`, `RGBController_AorusATC800.h`

Physical Gigabyte AORUS ATC800 hardware was not present for this contraction. No
feature report was sent during migration. The family remains release-blocked by
the global hardware-evidence policy until a matching device completes its live
test.

## GigabyteCastor3Controller

- Rust package: `openrustygb-driver-gigabyte-castor3`
- Device: Gigabyte Aorus Waterforce X II 360 AIO cooler (Castor3 HID controller)
- Match: VID `0414`, PID `7A5E`, interface `0`, usage `0000:0002`
- Preserved model: one shared `LED Ring` zone for pump ring and fans; Off plus Static, Pulse, Spectrum Cycle, Flash, Double Flash, Gradient, Color Shift, Wave, Rainbow, Tri-Color, Spin, and Switch hardware effects; speed `1..5`, brightness `1..10`, and the upstream mode-specific color-count ranges
- Preserved transport/lifecycle: 6144-byte HID OUT reports with report ID `99` and zero padding; constructor-equivalent firmware query `DE 00` followed by one timed 255-byte input read with the native 2000 ms timeout and optional incoming `99` report-ID stripping; no added pacing
- Preserved protocol: `C9` effect selection with speed multiplied by 20, `CD` single-color writes, `B0..B3` palette registers padded to eight colors by repeating the last supplied color, `B6` commit, Gradient's brightness-in-`b4` special case, Color Shift's `08/02` parameters, and Off's exact Static/zero-speed/black sequence
- App integration: `probe-gigabyte-castor3` performs HID enumeration only and does not open hardware or issue the firmware query; `set-gigabyte-castor3 --confirm-reversible-write <mode> <speed> <brightness> [RRGGBB...]` revalidates a unique endpoint, performs the native firmware query, then applies one hardware-effect transaction
- Verification: exact matcher negatives, Off/Gradient/firmware-color/palette packet goldens, 6144-byte zero-padding checks, firmware response parsing, settings/model validation, focused tests and strict Clippy; app compile is presently blocked by unrelated concurrent MNT/Kraken integration errors
- Deleted native files: `GigabyteCastor3Controller.cpp`, `GigabyteCastor3Controller.h`, `GigabyteCastor3ControllerDetect.cpp`, `RGBController_GigabyteCastor3.cpp`, `RGBController_GigabyteCastor3.h`

Physical Gigabyte Castor3 hardware was not present for this contraction. No
firmware query or lighting write was executed. The family remains release-blocked
by the global hardware-evidence policy until a matching device completes its live test.

## RealtekARGBController

- Rust package: `openrustygb-driver-realtek-argb`
- Device: Realtek RTL9209 USB ARGB bridge
- Match: VID `0BDA`, PID `9209`, usage page `FF00`, usage `0001`; upstream does not constrain interface
- Preserved model: up to five enabled linear ARGB groups, native fixed/resizable group topology, global 400-LED budget, Direct plus Static, Blink, Breathing, Spectrum, Scroll, Rainbow Scroll, Running Water, Sliding, Wide Sliding, Rainbow Sliding, Rainbow Fade Sliding, Newton Cradle, Meteor, ZigZag, Starry Night, and Stack effects; brightness `0..255`; effect speed `1..100`
- Preserved HID framing: exact 31-byte `VSBC` command stage, native data-channel selection (`59/64`, `5A/512`, `5B/1200`, `5C/2048`, `57/4096`), and 13-byte `XSBS` completion read. Write payload byte zero is copied into command byte four before data byte zero is replaced with the channel report ID, matching the native quirk.
- Preserved state protocol: write-unlock read at `AC004000`; support/firmware/header/group reads; group ownership command `4C/01`; ARGB header and 96-byte group-state writes via `4C/02`; Direct via `4C/03` with sync method `6`; effect ID/cycle/colors/subcommand layout; native cycle interpolation from `10000` to `200` ms; direction/random flags share the native subcommand bit.
- App integration: `probe-realtek-argb` is HID-enumeration-only and never opens hardware or sends support/topology queries. `set-realtek-argb --confirm-reversible-write <group> <mode> <speed> <brightness> <left|right> <fixed|random> [RRGGBB...]` revalidates one exact endpoint and performs only explicitly confirmed lighting-state exchanges.
- Safety boundary: upstream zone resizing rewrites flash-backed LED-count state, reboots the controller, waits two seconds, and rescans. Rust preserves the protocol/topology semantics needed to represent this behavior, but the CLI intentionally does not expose flash writes, reboot, or automatic rescan because those are persistent/device-lifecycle operations outside the authorized lighting surface.
- Verification: exact matcher negative, all channel boundaries, command-length/payload-byte-zero quirk, effect state/cycle golden, topology/model test, full three-stage write ordering, focused formatting/tests/strict Clippy. App compilation is presently blocked before this code by unrelated concurrent edits at the top of `openrustygb-app/src/main.rs`.
- Deleted native files: `RealtekARGBController.cpp`, `RealtekARGBController.h`, `RealtekARGBControllerDetect.cpp`, `RGBController_RealtekARGB.cpp`, `RGBController_RealtekARGB.h`.

Physical Realtek RTL9209 ARGB hardware was not present for this contraction. No
device was opened and no HID feature report was sent during validation.

## ClevoLightbarController

- Rust package: `openrustygb-driver-clevo-lightbar`
- Device: CLEVO laptop lightbar using ITE 8291 revision 0.03
- Match: VID `048D`, PID `7001`, usage `FF03:0002`; the native detector does not constrain interface
- Preserved model: one Lightbar LED; Direct, Breathing, Wave, Bounce, Marquee, Scan, and Off modes; brightness `0..100`; UI speed `1..10`
- Preserved output: exact 8-byte feature reports for color, mono brightness, hardware mode, and the four-report device-specific off sequence
- Preserved behavior: color reports precede color-capable effects; Wave and Marquee send no color; UI speed is inverted to the device's `1=fastest, 10=slowest` encoding; Direct preserves the native default speed byte `11`
- Preserved metadata: shared Rust HID inventory now carries the USB release number and formats firmware as native `major.minor` text such as `3.07`
- Safety correction: mode-dependent brightness and speed values are validated before packet construction
- Verification: product/usage matcher tests across arbitrary interfaces, Direct/Wave/off/brightness packet goldens, inverse-speed and bounds tests, firmware and model-shape tests, executable read-only probe and guarded hardware-mode command, workspace Clippy and tests
- Deleted native files: `ClevoLightbarController.cpp`, `ClevoLightbarController.h`, `ClevoLightbarControllerDetect.cpp`, `RGBController_ClevoLightbar.cpp`, `RGBController_ClevoLightbar.h`

Physical CLEVO Lightbar hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## SkydimoHIDController

- Rust package: `openrustygb-driver-skydimo-sk0902`
- Device: Skydimo SK0902 headset stand
- Match: VID `1A86`, PID `E316`, interface `0`, usage `FF00:0001`
- Preserved model: 49 individually addressable LEDs in the native serpentine 7x7 Matrix map with one Direct mode
- Preserved metadata: manufacturer and product strings form the displayed device name, with the same Skydimo/HID Device fallbacks
- Preserved output: RGB input is converted to GRB, split into 60/60/27-byte chunks starting at LEDs `0`, `20`, and `40`, and sent as exact 64-byte output reports
- Preserved integrity and commit: each data report carries polynomial-`07` CRC-8 over bytes `0..62`; the final `01 FF FF 31` report carries marker `1E` at byte 60 and intentionally no CRC
- Safety correction: frame construction requires the controller's exact 49-color topology instead of silently truncating or padding an invalid caller frame; every write is checked for its exact native length
- Verification: exact endpoint matcher tests, GRB/chunk/start-index/CRC/frame-end packet goldens, serpentine matrix and model-shape tests, executable read-only probe and guarded 49-color command, workspace Clippy and tests
- Deleted native files: `SkydimoHIDController.cpp`, `SkydimoHIDController.h`, `SkydimoHIDControllerDetect.cpp`, `RGBController_SkydimoHID.cpp`, `RGBController_SkydimoHID.h`

Physical Skydimo SK0902 hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## SkydimoSerialController

- Rust package: `openrustygb-driver-skydimo-serial`
- Devices: Skydimo serial products detected through USB serial VID `1A86`, PID `7523` at 115200 baud
- Preserved detection: exact USB-serial enumeration followed by the non-state-changing `Moni-A` six-byte identity query, up to ten 64-byte reads, CR/LF termination, `SK` prefix validation, uppercase six-byte model ID, and optional binary serial bytes rendered as uppercase hex
- Preserved model table: all 42 pinned model IDs, including fixed strips, two-sided layouts, three/four-sided perimeter layouts, resizable unknown devices (`0..150`), and SK0410 (`0..300`)
- Preserved topology: fixed model LED counts and native perimeter/side matrix construction with `FFFFFFFF` unmapped cells; resizable models retain one manually sized `Output 1` zone
- Preserved output/lifecycle: exact `41 64 61 00` (`Ada\0`) header, big-endian 16-bit LED count, RGB byte order, native partial-write retry loop, and the controller-shutdown all-black frame serializer
- Preserved model metadata: `Skydimo <MODEL>`, vendor `Skydimo`, `Skydimo Serial Device`, serial location `Serial: <port>`, one Direct per-LED mode, and 1-based LED names
- Safety boundary: `probe-skydimo-serial` enumerates matching serial endpoints only and explicitly does not open a port; `set-skydimo-serial` requires `--confirm-reversible-write`, refuses ambiguous endpoints, revalidates the USB endpoint before opening, identifies the model before frame output, and validates fixed/resizable LED counts. No serial port was opened and no hardware write was executed during migration
- Verification: detector constants/query flow, identity parsing, all model-table layout logic, matrix population, byte-exact RGB frame, invalid color counts, model metadata, focused format/tests/strict Clippy, app guard wiring, inventory ledger, and native deletion after parity checks
- Deleted native files: `SkydimoSerialController.cpp`, `SkydimoSerialController.h`, `SkydimoSerialControllerDetect.cpp`, `RGBController_SkydimoSerial.cpp`, `RGBController_SkydimoSerial.h`

Physical Skydimo serial hardware was not exercised during this contraction.
The family remains release-blocked by the global hardware-evidence policy until
a matching device completes live validation.

## FanBusController

- Rust package: `openrustygb-driver-fan-bus`
- Detection/configuration: preserves settings key `FanBusDevices`; each configured serial `port` is opened at 38400 baud and scans native addresses `0x03..0xFE`
- Preserved bus lifecycle: pending input is discarded, `FF` is written, the native 10 ms settle delay is observed, and an echoed byte selects half-duplex response handling; register reads send exact `01 <register> <device> 00 FF` messages and read either one byte or the sixth half-duplex byte
- Preserved controller discovery: register `00` is queried across every native address and each successful response creates one controller at `FanBus: <port>:<decimal-address>`
- Preserved model: `FanBus Device`, Cooler type, one `Fan LEDs` zone with four LEDs named `LED 0` through `LED 3`, and one Direct per-LED mode
- Preserved output: four RGB LEDs map to registers `10..1B` in RGB order; the 12 five-byte writes plus `00 0C <device> 01 FF` apply command are queued into the same exact 65-byte serial transaction
- Safety correction: device addresses and the fixed four-color topology are validated before output; short initialization/output writes are surfaced as errors rather than silently accepted
- App safety boundary: `probe-fanbus <PORT>` checks serial enumeration metadata only and does not open the port or send the FanBus probe; `set-fanbus --confirm-reversible-write <PORT> <address-3-254> <4 colors>` is the only hardware-opening/output path
- Verification: 8 focused driver tests cover constants/messages, exact 65-byte RGB transaction, invalid address/color count, full/half-duplex initialization and reads, short writes, model metadata/location; focused rustfmt and strict Clippy pass. No serial port was opened and no hardware write was executed during migration
- Deleted native files: `FanBusController.cpp`, `FanBusController.h`, `FanBusControllerDetect.cpp`, `FanBusInterface.cpp`, `FanBusInterface.h`, `RGBController_FanBus.cpp`, `RGBController_FanBus.h`

Physical FanBus hardware was not exercised during this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes live validation.

## EKController

- Rust package: `openrustygb-driver-ek-loop-connect`
- Device: EK Loop Connect
- Match: VID `0483`, PID `5750`, interface `0`, usage `FFA0:0001`
- Preserved model: one Loop Connect LED; Static, Breathing, Fading, Marquee, Covering Marquee, Pulse, Spectrum_Wave, Alternating, and Candle modes; speed `0..8`
- Preserved metadata: HID manufacturer and product strings form the displayed name, with `EK Loop Connect` as the fallback when either string is unavailable
- Preserved output: exact 63-byte HID output report built from the native per-mode 16-byte templates, RGB at bytes `16..18`, speed at byte `14`, command override `10` at byte `10`, and trailer `FF 00` at bytes `47..48`
- Preserved speed encoding: animated modes use the native lookup table `00,0C,19,25,32,3E,4B,57,64`; Static ignores speed and encodes zero
- Safety correction: animated speeds are validated before indexing the native table, RGB state is deterministic, and short HID writes fail instead of being silently ignored
- Verification: exact endpoint matcher tests, Static and Candle packet goldens, speed bounds and model-shape tests, executable read-only probe and guarded hardware-mode command, workspace Clippy and tests
- Deleted native files: `EKController.cpp`, `EKController.h`, `EKControllerDetect.cpp`, `RGBController_EKController.cpp`, `RGBController_EKController.h`

Physical EK Loop Connect hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## LuxaforController

- Rust package: `openrustygb-driver-luxafor-flag`
- Device: Luxafor Flag
- Match: VID `04D8`, PID `F372`; the native detector does not constrain interface or usage
- Preserved model: Flag and Rear zones with three LEDs each; Direct plus Traffic Lights, Pattern 2, Pattern 3, Pattern 4, Police, Pattern 6, Pattern 7, and Pattern 8
- Preserved output: exact 9-byte HID reports with physical LED indices `1..6`; Direct uses mode `1`, fixed changing time `100`, and one packet per LED; patterns use mode `6`, pattern ID `1..8`, and repeat `255`
- Preserved dormant protocol: Rust packet constructors retain the native Fade, Strobe, and Wave formats even though OpenRGB currently leaves those modes hidden
- Preserved pseudo-modes: pattern description values remain `6 + (pattern << 8)`, matching the native controller's combined mode/type representation
- Safety correction: Direct commands require all six colors and every HID write must accept the complete native report
- Verification: product-only matcher tests, all five packet-format goldens, Direct physical-order and color-count tests, pseudo-mode and model-shape tests, executable read-only probe and guarded Direct/pattern commands, workspace Clippy and tests
- Deleted native files: `LuxaforController.cpp`, `LuxaforController.h`, `LuxaforControllerDetect.cpp`, `RGBController_Luxafor.cpp`, `RGBController_Luxafor.h`

Physical Luxafor Flag hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## AOCMouseController

- Rust package: `openrustygb-driver-aoc-gm500-mouse`
- Device: AOC GM500 mouse
- Match: VID `3938`, PID `1179`, interface `1`, usage `FF19:FF19`
- Preserved model: Logo and Scroll Wheel single-LED zones; Direct, Spectrum Cycle, Breathing, Flashing, Wave, Rainbow Wave, and DPI modes
- Preserved mode variants: random-color Breathing and Flashing retain their native `80`-bit protocol variants even though upstream exposes them as a color behavior of the same displayed mode
- Preserved output: exact 60-byte feature report, including both RGB triplets at bytes `51..56`, the native fixed fields and trailers, brightness `0..3`, reverse-ordered speed `3..1`, and clockwise/counter-clockwise direction
- Preserved Direct behavior: Direct always uses native Static mode with high brightness, medium speed, and clockwise direction, matching `SendDirect`
- Safety correction: mode settings are validated before report construction and writes are isolated to the exact lighting endpoint
- Verification: exact endpoint matcher tests, Direct and random-mode packet goldens, brightness/speed bounds, DPI no-speed behavior, model-shape tests, executable read-only probe and guarded hardware-mode command, workspace Clippy and tests
- Deleted native files: `AOCMouseController.cpp`, `AOCMouseController.h`, `AOCMouseControllerDetect.cpp`, `RGBController_AOCMouse.cpp`, `RGBController_AOCMouse.h`

Physical AOC GM500 hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## InstantMouseController

- Rust package: `openrustygb-driver-instant-mice`
- Devices: Advanced GTA 250, Anko KM43243952, Anko KM43277483, and AntEsports GM600 USB gaming mice
- Match: VID `30FA`; PIDs `1030`, `1440`, `1540`, and `1040`; interface `1`; usage `FF01:0001`
- Preserved model: one Mouse LED; Direct, Rainbow wave, Spectrum cycle, Breathing, Fill, Loop, and Off on all models; Enrpatured, Flicker, Ripple, and Star treck on the AntEsports GM600
- Preserved model quirk: the AntEsports GM600 uses breathing ID `09`; the other models use `08`
- Preserved output: exact 8-byte mode feature report plus six color feature reports for DPI slots `0,2,4,6,8,10`; 8-bit RGB is quantized and inverted into the native 4-bit channel encoding
- Preserved Off behavior: first select Direct mode with zero brightness, then send the native encoded black color to all six slots
- Safety correction: unsupported Ant-only modes and settings outside speed `0..5` or brightness `0..7` are rejected; inputs for fields not exposed by a mode are normalized to the upstream defaults
- Verification: all four endpoint matchers, color quantization and DPI-slot packet goldens, Direct/Breathing/Off sequence goldens, Ant mode isolation and model-shape tests, executable read-only probe and guarded mode command, workspace Clippy and tests
- Deleted native files: `InstantMouseController.cpp`, `InstantMouseController.h`, `InstantMouseControllerDetect.cpp`, `InstantMouseDevices.h`, `RGBController_InstantMouse.cpp`, `RGBController_InstantMouse.h`

Physical supported Instant mouse hardware was not present for this contraction.
The family remains release-blocked by the global hardware-evidence policy until
a matching device completes its live test.

## LaviewTechnologyController

- Rust package: `openrustygb-driver-glorious-model-i`
- Device: wired Glorious Model I mouse
- Match: VID `22D4`, PID `1503`, interface `1`, usage `FF01:0002`
- Preserved model: one Mouse LED; Custom, Flashing, Chase, Wave, Spectrum Cycle, Breathing, Spectrum Breathing, Rainbow Wave, and Off modes
- Preserved output: exact 64-byte `A1 0C` profile feature report; mode at byte `16`, brightness at `56`, speed at `58`, and the native 21-byte factory palette for hardware effects
- Preserved color behavior: Custom and Breathing place the selected RGB value at bytes `17..19`; other modes retain the native palette needed for effects omitted by the official control application
- Preserved metadata: HID manufacturer, serial number, and decimal USB release number remain the vendor, serial, and firmware surfaces
- Safety correction: public brightness `0..100` and animated speed `1..100` are validated, then safely saturated at the protocol maximum `64`; this replaces the native reversed `std::clamp` arguments and their undefined precondition
- Verification: exact endpoint matcher tests, Custom/Breathing color packet goldens, palette/effect packet golden, setting saturation and bounds tests, Off packet, firmware and model-shape tests, executable read-only probe and guarded mode command, workspace Clippy and tests
- Deleted native files: `LaviewTechnologyDetector.cpp`, `LaviewTechnologyController.cpp`, `LaviewTechnologyController.h`, `RGBController_LaviewTechnology.cpp`, `RGBController_LaviewTechnology.h`

Physical Glorious Model I hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## HYTEKeyboardController

- Rust package: `openrustygb-driver-hyte-keeb-tkl`
- Device: HYTE Keeb TKL keyboard
- Match: VID `3402`, PID `0300`, usage `FF11:00F0`; the native detector does not constrain the interface
- Preserved model: one 98-key matrix zone and one linear 63-LED Underglow zone with Direct per-LED color
- Preserved layout: the original TKL key values, five media keys, five independently addressable space-bar positions, and seven-row matrix map
- Preserved output: keyboard feature selector `00 04 F0` followed by six 65-byte output pages, then underglow selector `00 04 F1` followed by three 65-byte output pages; RGB bytes remain continuous across page boundaries
- Safety correction: unused protocol positions and packet tails are deterministically black, replacing native reads from uninitialized and one-past-the-end keyboard color storage; every 65-byte output must be accepted in full
- Verification: exact usage matcher tests, key-value mapping and page-boundary packet goldens, zone order and report-count tests, color-count and model-shape tests, executable read-only probe and guarded 161-color command, workspace Clippy and tests
- Deleted native files: `HYTEKeyboardController.cpp`, `HYTEKeyboardController.h`, `HYTEKeyboardControllerDetect.cpp`, `RGBController_HYTEKeyboard.cpp`, `RGBController_HYTEKeyboard.h`

Physical HYTE Keeb TKL hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## IntelArcA770LEController

- Rust package: `openrustygb-driver-intel-arc-a770-le`
- Device: Intel Arc A770 Limited Edition graphics card
- Match: VID `2516`, PID `01B5`, interface `1`, usage page `FF00`; the native detector does not constrain usage
- Preserved model: Fan 1 and Fan 2 zones with 16 LEDs each, Back with 8, Ring with 50, and one Logo LED; Direct per-LED color and the native fixed `0..0` brightness surface
- Preserved metadata: product name and description `Intel Arc A770 Limited Edition`, vendor `Cooler Master`, exact HID-path identity, and the firmware string decoded from alternating response bytes
- Preserved initialization: firmware request `12 20`, enable `41 03`, then apply `51 28`, each as a 65-byte write followed by its 64-byte response
- Preserved output: 91 logical colors are serialized with the original LED IDs into seven `C0 01` packets of at most 15 LEDs; the white-only logo uses the maximum RGB channel in its red byte
- Safety correction: all writes and acknowledgements must be complete, invalid color counts are rejected, and transfer errors no longer leave response data unchecked
- Verification: exact interface/page matcher tests, firmware response golden, enable/apply order golden, LED-ID/chunk/color/logo packet goldens, incomplete-acknowledgement rejection, color-count and model-shape tests, executable read-only probe and guarded 91-color command, workspace Clippy and tests
- Deleted native files: `IntelArcA770LEController.cpp`, `IntelArcA770LEController.h`, `IntelArcA770LEControllerDetect.cpp`, `RGBController_IntelArcA770LE.cpp`, `RGBController_IntelArcA770LE.h`

Physical Intel Arc A770 Limited Edition hardware was not present for this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a matching device completes its live test.

## SkyloongController

- Rust package: `openrustygb-driver-skyloong-gk104-pro`
- Device: Skyloong GK104 Pro keyboard
- Match: VID `1EA7`, PID `0907`, interface `1`; the native detector does not constrain usage page or usage
- Preserved model: one 106-key ANSI full-size matrix zone, Direct per-LED color, brightness `0..127`, and mode value `FFFF`
- Preserved layout: the Keyboard Layout Manager's ANSI removals, shifted right key cluster, separate Left/Right Space LEDs, original 132-slot protocol values, and final 6-by-21 matrix map
- Preserved lifecycle: CRC-protected Ping, Online, Ping reports on open and Offline on actor shutdown
- Preserved output: 106 logical colors populate the original 528-byte LE definition, emitted as nine 56-byte chunks plus one 24-byte chunk, followed by the CRC-protected persistent-save command
- Safety correction: brightness and exact color count are validated before opening hardware, every 65-byte report must be accepted in full, unused protocol slots are deterministically zeroed, and persistent writes require the explicit `--confirm-persistent-write` guard
- Verification: exact interface matcher tests, CRC goldens, lifecycle-order tests, slot/chunk/brightness/save packet goldens, invalid-setting and short-write rejection, exact layout/model tests, executable read-only probe and guarded 106-color command, workspace Clippy and tests
- Deleted native files: `SkyloongControllerDetect.cpp`, `SkyloongGK104ProController.cpp`, `SkyloongGK104ProController.h`, `RGBController_SkyloongGK104Pro.cpp`, `RGBController_SkyloongGK104Pro.h`

Physical Skyloong GK104 Pro hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## AnnePro2Controller

- Rust package: `openrustygb-driver-anne-pro-2`
- Device: Obinslab Anne Pro 2 keyboard
- Match: interface `1` for VID/PID `04D9:8008`, `04D9:8009`, `04D9:A292`, `04D9:A293`, and `3311:A297`; the native detectors do not constrain usage page or usage
- Preserved model: one 61-key matrix zone, Direct per-LED color, the original key names, and the 5-by-14 logical matrix
- Preserved output: 61 logical colors map into the original 70 physical RGB positions and 210-byte frame, fragmented into five 64-byte reports with service header `00 7B 10 41`, command header `20 03 FF 02`, packet markers `50..54`, and the native 50 ms pacing after each write
- Safety correction: nine physical gap positions and the final report tail are deterministically zero-filled, replacing native uninitialized memory and an out-of-bounds final-packet read; exact color count and complete 64-byte writes are required
- Preserved metadata: name `Anne Pro 2`, vendor `Obinslab`, description `Obinslab Anne Pro 2 Device`, HID path, and endpoint serial metadata
- Verification: all five endpoint matcher tests, header/fragment-size and zero-tail goldens, physical-gap mapping golden, short-write and invalid-count rejection, matrix/model tests, executable read-only probe and guarded 61-color command, workspace Clippy and tests
- Deleted native files: `AnnePro2ControllerDetect.cpp`, `AnnePro2Controller.cpp`, `AnnePro2Controller.h`, `RGBController_AnnePro2.cpp`, `RGBController_AnnePro2.h`

Physical Anne Pro 2 hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## IonicoController

- Rust package: `openrustygb-driver-ionico`
- Devices: Ionico Keyboard with 4 LEDs in one linear zone and Ionico Light Bar with 22 LEDs in one linear zone
- Match: keyboard `048D:CE00` at usage `FF12:0001`; front bar `048D:6005` at usage `FF03:0001`; the native detectors do not constrain interface
- Preserved modes: Direct, Breathing, Wave, and Off on both models; keyboard-only Flashing; front-bar-only Raindrops; brightness `0..50`, effect speed `0..10`, and seven mode-specific colors
- Preserved feature output: mode command `08 02`, indexed color command `14`, Off command `09 02`, and manual BIOS save command `1A 00 01 04 00 00 00 01`
- Preserved front-bar direct output: mode `33`, `12` start marker, one 65-byte RBG-ordered output, then the `12 00 01` finish marker
- Safety correction: the final front-bar LED retains its actually transmitted red byte at report byte 64 while out-of-bounds blue/green writes are removed; all other bytes are deterministic and the 65-byte output must be accepted in full
- Verification: exact page/usage matcher tests, keyboard Direct and effect goldens, front-bar mixed-report/RBG/final-byte golden, model-mode/color/range validation, Off/save goldens, short-write rejection, model descriptions, executable read-only probe, guarded reversible mode command, guarded persistent-save command, workspace Clippy and tests
- Deleted native files: `IonicoControllerDetect.cpp`, `IonicoController.cpp`, `IonicoController.h`, `RGBController_Ionico.cpp`, `RGBController_Ionico.h`

Physical Ionico hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## XPGSummonerKeyboardController

- Rust package: `openrustygb-driver-xpg-summoner`
- Device: XPG Summoner Gaming Keyboard
- Match: VID `125F`, PID `9418`, interface `2`, usage `FF01:0001`
- Preserved model: one 104-key ANSI full-size matrix zone and Direct per-LED color
- Preserved layout: the original 6-by-21 matrix, 104 logical key names, and all 126 physical protocol positions, including the 22 non-key gaps
- Preserved lifecycle: exact 265-byte `07 EA` initialization when opened and terminate-color report on shutdown, each followed by the native 2 ms delay
- Preserved output: fixed brightness `100`, RGB channel order, 504-byte four-byte-per-position frame, and two `07 A3 08` output reports carrying 256 then 248 frame bytes with native 2 ms pacing
- Safety correction: callers must provide exactly 104 colors, all unused protocol positions and report tails are deterministically zero, and every 265-byte HID write must be accepted in full
- Verification: exact endpoint matcher tests, lifecycle and packet-fragment goldens, logical-to-protocol slot checks, invalid-count and short-write rejection, matrix/model tests, executable read-only probe and guarded 104-color command, workspace Clippy and tests
- Deleted native files: `XPGSummonerControllerDetect.cpp`, `XPGSummonerController.cpp`, `XPGSummonerController.h`, `RGBController_XPGSummoner.cpp`, `RGBController_XPGSummoner.h`

Physical XPG Summoner hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## DuckyKeyboardController

- Rust package: `openrustygb-driver-ducky-keyboard`
- Devices: Ducky Shine 7 / Ducky One 2 RGB and Ducky One 2 RGB TKL
- Match: VID `04D9`; full-size PID `0348` or TKL PID `0356`; interface `1`; the native detectors do not constrain usage page or usage
- Preserved model: one full-size 132-position or TKL 108-position keyboard matrix zone, Direct per-LED color, mode value `FFFF`, and the original standardized key labels including unused positions
- Preserved layouts: the original 6-by-23 full-size and 6-by-19 TKL matrix maps
- Preserved lifecycle: exact 65-byte `00 41 01` direct-mode initialization with native 2 ms pacing when the endpoint is opened
- Preserved output: initialize-color report, eight `00 56 83` data reports carrying 40 then seven 60-byte chunks, terminate report `00 51 28`, RGB order, and native 2 ms pacing after every report
- Safety correction: model-specific color counts are required, all unused color-buffer bytes and packet fields are deterministically zero instead of transmitting native uninitialized stack data, and every 65-byte HID write must be accepted in full
- Verification: both product/interface matchers, initialization and full transaction packet goldens, RGB fragmentation and zero-tail checks, invalid-count and short-write rejection, exact matrices/model metadata, executable read-only probe and guarded model-sized command, workspace Clippy and tests
- Deleted native files: `DuckyKeyboardControllerDetect.cpp`, `DuckyKeyboardController.cpp`, `DuckyKeyboardController.h`, `RGBController_DuckyKeyboard.cpp`, `RGBController_DuckyKeyboard.h`

Physical supported Ducky hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## ThermaltakePoseidonZRGBController

- Rust package: `openrustygb-driver-thermaltake-poseidon-z-rgb`
- Device: Thermaltake Poseidon Z RGB keyboard
- Match: VID `264A`, PID `3006`, interface `1`, usage page `FF01`; the native detector does not constrain usage
- Preserved model: one 104-key matrix zone; Direct, Static, Wave, Ripple, and Reactive modes; Wave speed `5..16` and left/right direction
- Preserved layout: the original 6-by-23 matrix, standardized key labels, and 104 sparse protocol offsets
- Preserved Direct output: separate 264-byte red/green and blue feature reports, profile `1`, RGB channel placement, and the native 5 ms inter-report delay
- Preserved profile output: effect control report, native 200 ms settling delay, red/green/blue profile reports with 10 ms pacing, then final control reapply
- Preserved persistence boundary: Static and hardware-effect profile writes require `--confirm-persistent-write`; Direct uses the reversible-write guard
- Safety correction: commands require exactly 104 colors, reject invalid Wave speeds, normalize settings unused by other modes to upstream defaults, and zero every unused report byte
- Verification: exact endpoint matcher, Direct channel/offset goldens, profile channel/control/range goldens, normalization and invalid-count tests, exact matrix/model metadata, executable read-only probe, guarded reversible and persistent commands, workspace Clippy and tests
- Deleted native files: `ThermaltakePoseidonZRGBControllerDetect.cpp`, `ThermaltakePoseidonZRGBController.cpp`, `ThermaltakePoseidonZRGBController.h`, `RGBController_ThermaltakePoseidonZRGB.cpp`, `RGBController_ThermaltakePoseidonZRGB.h`

Physical Thermaltake Poseidon Z RGB hardware was not present for this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a matching device completes its live test.

## RedSquareKeyroxController

- Rust package: `openrustygb-driver-red-square-keyrox`
- Devices: Red Square Keyrox TKL and Red Square Keyrox TKL V2 keyboards
- Match: VID `1A2C`, PID `1511` or `2511`, interface `3`, usage `FF00:0002`
- Preserved model: one 87-key TKL matrix zone; Custom, Wave, Const, Breathe, Heartrate, Point, Winnower, Stars, Spectrum, Plumflower, Shoot, Ambilight Rotate, and Ripple modes
- Preserved settings: Custom brightness `0..255`; hardware-effect brightness `0..127`; effect speed `0..4`; four-way Wave direction; up/down Winnower and Ambilight Rotate direction; fixed and random mode colors where upstream exposes them
- Preserved layout: the original 6-by-18 matrix, standardized key labels, and all 87 logical-to-protocol sequence positions
- Preserved output: 521-byte feature reports with report ID `00`, Custom mode selection and per-key RGBA placement, hardware mode and mode-data reports, and the native 10 ms delay after every feature write
- Safety boundary: Custom per-key writes require `--confirm-reversible-write`; hardware-effect changes require `--confirm-persistent-write` because the device may retain them even though the protocol has no separate save command
- Safety correction: commands require exactly 87 colors, reject settings unsupported by the selected mode, enforce all upstream brightness and speed ranges, and zero every unused report byte
- Verification: both exact endpoint matchers, mode and mode-data packet goldens, logical-to-protocol color placement goldens, invalid-setting and invalid-count tests, exact matrix/model metadata, executable read-only probe, guarded Custom and hardware-effect commands, workspace Clippy and tests
- Deleted native files: `RedSquareKeyroxControllerDetect.cpp`, `RedSquareKeyroxController.cpp`, `RedSquareKeyroxController.h`, `RGBController_RedSquareKeyrox.cpp`, `RGBController_RedSquareKeyrox.h`

Physical Red Square Keyrox hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## ValkyrieKeyboardController

- Rust package: `openrustygb-driver-valkyrie-vk99`
- Devices: Valkyrie VK99 Pro and Valkyrie VK99 keyboards
- Match: VID `05AC`, PID `024F`, usage `FF13:0001`; interface `3` selects the 98-key Pro model and interface `2` selects the 102-key standard model
- Preserved model: one matrix keyboard zone and Direct per-key color for both layouts
- Preserved layouts: the original 6-by-22 matrices, standardized key labels, and model-specific 98-key and 102-key protocol code tables
- Preserved output: 65-byte feature reports with report ID `00`; one `04 20` initialization write and feature read; seven 64-byte key-code/RGB data fragments; zero and `04 02` termination writes; a final feature read; 1 ms operation pacing and 33 ms final settling delay
- Transport expansion: the Rust driver API and HID transport now expose a narrow feature-report reader that requires the caller to set the report ID and returns the accepted byte count
- Safety correction: callers must provide the exact model-specific color count, every unused packet byte is zero, and endpoint selection distinguishes the two interfaces even though both models share a VID/PID
- Verification: both exact interface matchers, lifecycle and fragmentation goldens, logical RGB and key-code placement checks, write/read ordering, invalid-count tests, both exact matrices and model descriptions, executable read-only probe, guarded model-specific commands, workspace Clippy and tests
- Deleted native files: `ValkyrieKeyboardControllerDetect.cpp`, `ValkyrieKeyboardController.cpp`, `ValkyrieKeyboardController.h`, `RGBController_ValkyrieKeyboard.cpp`, `RGBController_ValkyrieKeyboard.h`

Physical Valkyrie VK99 hardware was not present for this contraction. The
family remains release-blocked by the global hardware-evidence policy until a
matching device completes its live test.

## MSILaptopController

- Rust package: `openrustygb-driver-msi-laptop`
- The SteelSeries keyboard and lightbar require the DMI manufacturer
  `Micro-Star International Co., Ltd.` and a matching chassis.
  Raider A18 HX A9WJG, Raider A18 HX A7VHG and Raider 18 HX AI A2XWIG use
  keyboard `1038:1122` and lightbar `1038:1161` on interface 0.
  Raider GE68HX 13VF uses `1038:113A` and `1038:114B` on interface 0.
  GE68HX has offline identification and frame plans only.
- Preserved model: one 102-key 6-by-23 matrix keyboard zone and an ALC device with a three-LED linear Lightbar zone plus a single Logo zone
- KLC keyboard updates use two 525-byte feature reports with 64 and 38
  colors respectively. ALC updates fit in one report. Unused ID slots hold
  `FF`. The GE68HX lightbar has a separate plan for 53 locations followed
  by one 65-byte latch command.
- System identity boundary: Windows reads the BIOS registry values and Linux reads standard DMI sysfs values; unsupported or unreadable identities remain unmatched instead of broadening the HID detector
- Safety correction: callers must provide exactly 102 keyboard colors or four lightbar/logo colors, unused bytes are deterministic, and writes require the reversible-write guard plus a unique model-and-endpoint match
- Verification: exact DMI/product/interface matcher tests, packet header/ID/RGB/ignored-slot goldens, exact matrix coverage, model descriptions, transport dispatch, executable read-only probe, guarded model-specific commands, workspace Clippy and tests
- Deleted native files: `MSILaptopControllerDetect.cpp`, `MSILaptopController.cpp`, `MSILaptopController.h`, `RGBController_MSILaptop.cpp`, `RGBController_MSILaptop.h`

Physical supported MSI Raider A18 hardware was not present for this contraction.
The read-only probe identified this test system as a Lenovo 82AX and opened no
device. The family remains release-blocked by the global hardware-evidence
policy until a matching device completes its live test.

## AcerNitroHidKeyboardController

- Rust package: `openrustygb-driver-acer-nitro-hid`
- Logical devices: four-zone Acer Nitro HID keyboard and one-zone Acer Nitro chassis LED, both exposed by one shared endpoint
- Match: VID `0CF2`, PID `5130`, usage `FF5A:0001`; the native detector does not constrain interface
- Preserved modes: both profiles expose Direct, Static, Breathing, and Neon; the keyboard also exposes Wave, Shifting, Zoom, Meteor, and Twinkling
- Preserved settings: brightness `0..100`; keyboard effect speed `1..9`; chassis LED effect speed `1..5`; left/right Wave direction; one mode-specific color for Static and Breathing
- Preserved output: 11-byte `A4` feature reports; keyboard device ID `21`; chassis LED ID `65`; Direct uses one Static packet per logical zone with bit-select values; hardware modes use one all-zone `0F` packet
- Safety boundary: Direct uses `--confirm-reversible-write`; Static and hardware effects use `--confirm-persistent-write` because they select a device-managed lighting mode
- Safety correction: profile-specific modes, speeds, brightness, and color counts are validated; ambiguous endpoints are refused; unused report bytes are zero
- Verification: exact usage matcher negatives, keyboard per-zone Direct goldens, both device IDs, all-zone effect packets, profile range and mode checks, transport ordering, strict CLI parsers, executable read-only probe, guarded commands, workspace Clippy and tests
- Deleted native files: `AcerHidKeyboardControllerDetect.cpp`, `AcerNitroHidKeyboardController.cpp`, `AcerNitroHidKeyboardController.h`, `RGBController_AcerNitroHidKeyboard.cpp`, `RGBController_AcerNitroHidKeyboard.h`, `RGBController_AcerNitroHidLed.cpp`, `RGBController_AcerNitroHidLed.h`

Physical Acer Nitro HID hardware was not present for this contraction. The
read-only probe found no matching endpoint and opened no device. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## AOCKeyboardController

- Rust package: `openrustygb-driver-aoc-keyboard`
- Device: AOC GK500 full-size keyboard, covering native PIDs `1178` and `1229`
- Match: VID `3938`, usage page `FF19`, usage `FF19`; the native detector does not constrain interface
- Preserved layout: 104 logical ANSI full-size keys mapped through the pinned Keyboard Layout Manager values into the device's 120 physical RGB slots; unreferenced slots remain zero
- Preserved modes: Static, Spectrum Cycle, Breathing, React, Ripple, Radar, Fireworks, Flashing, Wave, Rainbow Wave, Concentric Circles, W Wave, and Direct
- Preserved settings: brightness `0..3`; effect speed uses the native inverted raw range `3..1` with default `2`; mode-specific and random colors remain distinct; Radar, Wave, Rainbow Wave, and Concentric Circles preserve left/right direction
- Preserved direction mapping: OpenRGB Left serializes as device counter-clockwise `01`; OpenRGB Right serializes as clockwise `00`, including the native Left default for non-directional mode packets
- Preserved output: 64-byte `09 21` start and `09 22` end output reports; 117-byte `14 01` hardware-mode feature report with mode-indexed settings and the `4A9E` additive checksum; 361-byte `20` custom feature report with separate 120-byte red, green, and blue planes
- Preserved pacing: hardware modes use 5 ms after start, 5 ms after configuration, and 10 ms after end; Direct uses 5 ms at all three boundaries
- Direct brightness parity: OpenRGB exposes brightness on Direct, but the native custom packet has no brightness field; Rust validates `0..3` while preserving the packet exactly
- Safety boundary: Direct uses `--confirm-reversible-write`; hardware-effect selection uses `--confirm-persistent-write`; all settings and the exact 104-color Direct count are validated before opening hardware, and ambiguous endpoint matches are refused
- Verification: both native PID matcher positives plus usage negatives, exact mode offsets/checksum/random/speed/direction goldens, logical-to-physical RGB plane mapping, unused-slot zeros, exact start/feature/end dispatch, short-output rejection, 104-key matrix coverage, mode metadata, strict CLI parsers, executable read-only probe, focused Clippy and tests
- Deleted native files: `AOCKeyboardControllerDetect.cpp`, `AOCKeyboardController.cpp`, `AOCKeyboardController.h`, `RGBController_AOCKeyboard.cpp`, `RGBController_AOCKeyboard.h`

Physical AOC GK500 hardware was not present for this contraction. The read-only
probe found no matching endpoint and opened no device. The family remains
release-blocked by the global hardware-evidence policy until a matching device
completes its live test.

## LenovoMotherboardController

- Rust package: `openrustygb-driver-lenovo-motherboard`
- Device: Lenovo motherboard fan-zone lighting controller
- Match: VID `17EF`, PID `C955`, usage page `FF89`, usage `00CC`; the native detector does not constrain interface
- Preserved zones: CPU FAN zone `12` followed by Rear FAN zone `11`, with one logical LED per zone
- Preserved modes: Static `01`, Sparkle `02`, Breathing `03`, Wave `04`, Specter `06`, Rainbow Wave `09`, and Random `0A`; Wave, Rainbow Wave, and Random expose no user color despite retaining RGB bytes on the wire
- Preserved settings: brightness `1..4`, speed `1..4`, with Static fixed to native speed `1`
- Preserved output: two zero-padded 64-byte feature reports per zone; the first is `CC <zone> <mode> <speed> <brightness> <RGB>`, while the paired save report begins `CC 28 06` and repeats the seven-byte zone payload at offset 33
- Safety boundary: every lighting command requires `--confirm-persistent-write` because the native controller marks every mode as automatic-save; settings are validated before opening hardware, ambiguous matches are refused, and a failed feature report stops the remaining transaction without retrying reports the device may already have saved
- Verification: exact endpoint matcher negatives, all seven wire mode values, CPU/rear report ordering and offsets, zero padding, hidden-color bytes, validation, stop-on-first-failure transport behavior, metadata parity, executable read-only probe, guarded CLI command, focused Clippy, and tests
- Deleted native files: `LenovoMotherboardControllerDetect.cpp`, `LenovoMotherboardController.cpp`, `LenovoMotherboardController.h`, `RGBController_LenovoMotherboard.cpp`, `RGBController_LenovoMotherboard.h`

Physical compatible Lenovo motherboard lighting hardware was not present for
this contraction. The read-only probe found no matching endpoint and opened no
device. The family remains release-blocked by the global hardware-evidence
policy until a matching device completes its live test.

## SRGBmodsController

- Rust package: `openrustygb-driver-srgbmods`
- Devices: SRGBmods Pico LED Controller and SRGBmods LED Controller v1
- Match: registered HID VID `16D0` with PID `1123` or `1205`; interface and usage are unconstrained; after the registered PID filter, the native product-string discriminator is preserved exactly (`SRGBmods Pico LED Controller` / `Pico LED Controller` for Pico, `LED Controller v1` for V1), including the native ability for either registered PID callback to select either implementation by product string
- Preserved Pico model: two manually configurable addressable RGB headers, `0..512` LEDs each, Direct `FFFF`, 20 RGB values per 65-byte output report, packet ID/last-packet/channel fields, zero padding, and the native channel-2 keepalive report contract at a five-second interval
- Preserved V1 model: one manually configurable addressable RGB header, `0..800` LEDs, Direct `FF`, Rainbow Wave `01`, Breathing Random `02`, Static `03`, and Breathing Specific `04`; brightness `0..255` and effect speed `0A..FF`
- Preserved V1 output: Direct first sends the zeroed `BB` configuration selecting software lighting, waits 200 ms, then sends `AA` color chunks of 20 RGB values; hardware modes send the `BB` hardware-lighting configuration with mode/speed/brightness/RGB fields and the same 200 ms pacing
- Safety boundary: Pico and V1 Direct commands require `--confirm-reversible-write`; V1 device-managed hardware modes require `--confirm-persistent-write`; persistent writes were not executed during this migration; ambiguous endpoints are refused
- Safety correction: configurable-zone maxima are enforced before packet construction, invalid Pico channels are rejected, every unused report byte is zero, and short writes stop the transaction
- Verification: exact VID/PID/product-string matcher tests (including cross-PID callback semantics), detector registration-name tests, Pico and V1 packet/chunk goldens, keepalive golden, V1 hardware mode/configuration goldens, native range/topology metadata, empty-zone behavior, focused Clippy and tests, executable read-only probe, and actor-backed guarded commands
- Deleted native files: `SRGBmodsControllerDetect.cpp`, `SRGBmodsPicoController.cpp`, `SRGBmodsPicoController.h`, `RGBController_SRGBmodsPico.cpp`, `RGBController_SRGBmodsPico.h`, `SRGBmodsLEDControllerV1.cpp`, `SRGBmodsLEDControllerV1.h`, `RGBController_SRGBmodsLEDControllerV1.cpp`, `RGBController_SRGBmodsLEDControllerV1.h`

Physical SRGBmods hardware was not present for this contraction. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## ElgatoKeyLightController

- Rust package: `openrustygb-driver-elgato-key-light`
- Device: configured Elgato KeyLight network light at TCP port `9123`
- Detection parity: native detection is settings-driven from `ElgatoKeyLightDevices.devices[].ip`; it performs no network discovery or reachability check, so the Rust probe reports a caller-supplied configured target without opening a socket
- Preserved model: one `Light` controller named `Elgato KeyLight`, vendor `Elgato`, description `Elgato KeyLight Device`, one Static mode, one `Keylight` zone, and one `Keylight` LED
- Preserved color conversion: OpenRGB integer RGB-to-HSV semantics are retained; HSV value is sent verbatim as brightness `0..255`, hue selects native Kelvin buckets `2900`, `4000`, `5000`, `6000`, or `7000`, and achromatic colors retain the native undefined-hue fallback to `7000`
- Preserved output: `PUT /elgato/lights HTTP/1.1` with key-sorted compact JSON, exact `Content-Length`, `Connection: close`, final CRLF pair, and the native extra terminating NUL byte written after the request
- Safety boundary: the read-only probe never opens a network socket; the color command requires `--confirm-reversible-write` and makes one TCP connection to the explicitly supplied configured target; no persistent-write path is exposed
- Verification: hue/Kelvin and grayscale parity tests, byte-exact JSON/HTTP golden including trailing NUL, settings/location and controller-model tests, transport-failure propagation, app reversible-write guard test, focused driver tests, and app compilation
- Deleted native files: `ElgatoKeyLightControllerDetect.cpp`, `ElgatoKeyLightController.cpp`, `ElgatoKeyLightController.h`, `RGBController_ElgatoKeyLight.cpp`, `RGBController_ElgatoKeyLight.h`

Physical Elgato KeyLight hardware was not present for this contraction. No network
probe or lighting write was executed. The family remains release-blocked by the
global hardware-evidence policy until a configured device completes its live test.

## CougarController

- Rust package: `openrustygb-driver-cougar`
- Devices: Cougar 700K EVO Gaming Keyboard and Cougar Revenger ST mouse
- Exact matches: keyboard `060B:7010`, interface `3`, usage page `FF00`, usage `0001`; Revenger ST `12CF:0412`, interface `0`, usage page `0001`, usage `0002`
- Keyboard parity: 113-key matrix/direct topology; native key-to-device ID map; nine 65-byte Direct chunks of at most 14 keys; first/middle/final packet flags `01/02/03`; exact buffer-reuse behavior on the final short packet; 1 ms inter-packet pacing; Static, Breathing, Spectrum Cycle, Reactive, Wave, Ripple, Star, Scan, Rhythm, Rain, Snake, Direct, and Off mode values; brightness `0..100`; native speed range/default `0A..01`/`05`; direction map `04,00,06,02,0B,0C`; Spectrum/Wave/Rhythm random semantics; and the manual-save `12 02` / profile-1-slot-0 / mode / `12 03` sequence with 10/150/10 ms delays
- Revenger ST parity: three one-LED zones (Bottom, Mouse wheel, Logo); constructor-time Direct activation on all zones; Direct, Off, Breathing, Swift, and Flow effect surface; exact 9-byte feature-register writes; seven-color effect programming; per-zone address/selector tables; Swift bottom-zone `(speed + 1) * 3` workaround; Flow's forced middle-zone Off behavior; and native apply report `C4 03 03 03`
- Safety boundary: keyboard Direct/effect changes and all Revenger ST commands require `--confirm-reversible-write`; keyboard manual save requires `--confirm-persistent-write`; the probe enumerates endpoints without opening hardware; no persistent or reversible hardware command was executed during migration
- Verification: exact detector negatives, Direct packet/chunk/key-map/final-tail goldens, keyboard mode/save headers, Revenger constructor/direct feature goldens, Swift/Flow special-case tests, mode/zone metadata checks, focused strict Clippy and tests; shared app compilation was temporarily blocked by unrelated concurrent ViewSonic integration errors after Cougar wiring
- Deleted native files: `CougarControllerDetect.cpp`, all four files under `CougarKeyboardController/`, and all four files under `CougarRevengerSTController/`

Physical Cougar hardware was not present for this contraction. The family remains
release-blocked by the global hardware-evidence policy until matching devices complete
their live tests.

## HyperXMicrophoneV2Controller

- Rust package: `openrustygb-driver-hyperx-microphone-v2`
- Device: HyperX QuadCast 2 S microphone
- Match: VID `03F0`, PID `02B5`, interface `1`, usage page `FF13`, usage `FF00`, preserving the native IPU detector exactly
- Preserved model: one 108-LED `Microphone` matrix zone, 12 columns by 9 rows, with the native 108-entry matrix mapping and zero-based `LED 0` through `LED 107` names
- Preserved direct output: one 64-byte `44 01 06` header followed by six `44 02 <packet>` color reports, 20 RGB LEDs per packet and eight LEDs in the final packet
- Preserved response contract: every output expects an echoed command pair in input bytes 14-15; missing or invalid responses are tracked without aborting later packets, with native 5-error flush, 10-error five-second pause, 10-second error window, 2-second response timeout, and 10 ms polling equivalents
- Preserved keepalive contract: native update threshold is 1 second with a 250 ms polling cadence; the Rust driver exports both timings for the long-lived runtime integration surface
- Preserved manual save serialization: `44 03 01 06`, six `44 04 <packet>` color reports, `42 02 ... E8 03` framerate report, then `40 01 ... FF`; constructing the transaction performs no I/O
- Safety boundary: direct color requires `--confirm-reversible-write`; the manual save path requires `--confirm-persistent-write`; persistent writes were not executed during this migration; ambiguous endpoints are refused and all 108 colors are validated before opening hardware
- Verification: exact detector negatives, byte-exact direct fragmentation, final-packet zero padding, acknowledged transport sequencing, byte-exact persistent-save serialization without I/O, matrix permutation/metadata parity, focused driver tests, app compilation, and read-only probe integration
- Deleted native files: `HyperXMicrophoneV2ControllerDetect.cpp`, `HyperXMicrophoneV2Controller.cpp`, `HyperXMicrophoneV2Controller.h`, `RGBController_HyperXMicrophoneV2.cpp`, `RGBController_HyperXMicrophoneV2.h`

No live HyperX QuadCast 2 S hardware validation was performed during this
contraction, and no persistent write was executed. The family remains
release-blocked by the global hardware-evidence policy until a matching device
completes its live test.

## LGMonitorController

- Rust package: `openrustygb-driver-lg-monitor`
- Device: LG 27GN950-B monitor rear-lighting controller
- Match: VID `043E`, PID `9A8A`, interface `1`, usage page `FF01`, usage `0001`; the commented native PID `9A57` remains intentionally unsupported because it was not registered upstream
- Preserved model: one `Monitor` controller, one linear `Screen` zone, 48 LEDs named `LED 1` through `LED 48`
- Preserved modes: Direct `08`; automatic-save Static `01`, Spectrum Cycle `05`, Rainbow Wave `06`, and Off `00`; hardware brightness remains `1..12` with default `12`, while Direct exposes per-LED color without brightness
- Preserved output: 65-byte HID output reports with leading report-ID zero, `53 43`/`45 44` framing, XOR checksum, native power/mode/brightness/static-slot commands, and Direct's exact 192-byte payload split into three 64-byte report bodies
- Preserved state/lifecycle: a fresh Direct update powers on, enables Direct, then sends three RGB fragments; subsequent Direct refreshes send only those fragments; the native Direct refresh threshold (`>500 ms`) and 15 ms keepalive poll cadence are retained as driver timing contracts
- Safety boundary: Direct requires `--confirm-reversible-write`; Static/Spectrum/Rainbow/Off require `--confirm-persistent-write` because upstream marks all four device-managed modes automatic-save; settings and exact 48-color Direct payloads are validated before opening hardware, ambiguous endpoint matches are refused, and persistent writes were not executed during migration
- Verification: exact detector positives/negatives, first/subsequent Direct packet goldens, Direct checksum/fragment mapping, persistent-mode packet goldens and validation, metadata/timing parity, focused driver format/Clippy/tests, app compilation, read-only probe integration, and actor-backed guarded commands
- Deleted native files: `LGMonitorControllerDetect.cpp`, `LGMonitorController.cpp`, `LGMonitorController.h`, `RGBController_LGMonitor.cpp`, `RGBController_LGMonitor.h`

Physical compatible LG monitor hardware was not present for this contraction. No
lighting write was executed. The family remains release-blocked by the global
hardware-evidence policy until a matching device completes its live test.

## CryorigH7QuadLumiController

- Rust package: `openrustygb-driver-cryorig-h7-quad-lumi`
- Device: CRYORIG H7 Quad Lumi cooler
- Match: VID `1E71`, PID `1712`; the native detector accepts any interface and usage
- Preserved model: cooler with `Logo` and `Underglow` linear zones, five LEDs each, named `<zone>, LED 1` through `<zone>, LED 5`
- Preserved modes and ordering: Direct `00`, Fading `01`, Rainbow Wave `02`, Marquee `03`, Cover Marquee `04`, Alternating `05`, Pulsing `07`, Breathing `06`; effect speed remains `0..4` with default `2`, including the native per-mode color-count limits and left/right support only on directional modes
- Preserved output: 65-byte HID reports beginning `02 4C`; channel is encoded as `zone + 1`, left direction sets bit `10`, color index occupies bits 5..7 of byte 4, speed occupies the low bits, and LED payload is native GRB at offset `5 + zone*15`
- Preserved initialization: guarded write sessions send the native firmware request `02 5C` as a safely zero-padded 65-byte report and parse the 17-byte response as `<byte 13>.<byte 14>`; this replaces the upstream undefined 65-byte read from a 17-byte C++ buffer with the intended deterministic wire image
- Safety boundary: the executable probe only enumerates HID metadata and explicitly opens no device/writes no report; direct/effect commands require `--confirm-reversible-write`, reject ambiguous matches, and no persistent-write path exists for this upstream family
- Verification: flexible matcher positives/negatives, firmware packet/parse and native short-read retry tests, direct zone-offset/GRB goldens, effect index/direction/speed/repetition goldens, invalid range/color-count and short-write tests, model-shape test, focused driver rustfmt/Clippy/tests, app compilation, and workspace tests
- Deleted native files: `CryorigH7QuadLumiController.cpp`, `CryorigH7QuadLumiController.h`, `CryorigH7QuadLumiControllerDetect.cpp`, `RGBController_CryorigH7QuadLumi.cpp`, `RGBController_CryorigH7QuadLumi.h`

Physical CRYORIG H7 Quad Lumi hardware was not present for this contraction. No
lighting or persistent write was executed. The family remains release-blocked by
the global hardware-evidence policy until a matching device completes its live test.

## AsusLegacyUSBController

- Rust package: `openrustygb-driver-asus-legacy-usb`
- Devices: ASUS Cerberus Mech keyboard, ASUS Sagaris GK1100 keyboard, and ASUS ROG Strix Claw mouse
- Exact detector parity: Cerberus `195D:2047`, interface `1`, usage `FF01:0001`; Sagaris `0B05:1835`, interface `1`, usage `FF02:0002`; Strix Claw `195D:1016`, interface `0`, usage `FF01:0001`
- Cerberus parity: native profile-one selection, 8-byte feature reports, all seven advertised hardware modes, brightness `0..4`, direction remapping, Custom per-key mode bitmask setup, all 105 native key IDs, one report per key, and the terminating key `FF` report
- Sagaris parity: native 65-byte output protocol, eight advertised modes, 4-bit global color storage, seven-color mode behavior, Starry Night color index `7`, mode-change color preservation semantics, response flushing, 20 ms acknowledgement read, 100 ms mode/color query timeouts, and native fallback-to-default/black behavior
- Strix Claw parity: firmware feature exchange `07 80`, two automatic-save On/Off feature reports controlling the scroll wheel and logo, and the two-zone/two-LED model
- Safe transport extension: added `TimedInputReader` to the driver API and HID transport so Sagaris can preserve its native timed read semantics without unsafe or platform-specific code
- Safety boundary: executable `probe-asus-legacy-usb` enumerates metadata only and opens no device; every lighting path requires `--confirm-persistent-write` because all advertised native effects are automatic-save; ambiguous endpoint matches are refused; settings are validated before opening hardware
- Verification: exact matcher positives/negatives, Cerberus packet/key-map goldens, Sagaris 4-bit serialization/query-timeout tests, Strix packet goldens, model-shape tests, focused rustfmt/strict Clippy/tests, and strict Clippy for the new driver-api/HID timed-input transport surface
- Deleted native files: `AsusLegacyUSBControllerDetect.cpp`; Cerberus controller/RGB source+headers; Sagaris controller/RGB source+headers; Strix Claw controller/RGB source+headers (13 files total)

No compatible ASUS legacy hardware was opened and no lighting or persistent
hardware write was executed during this contraction. The family remains
release-blocked by the global hardware-evidence policy until matching hardware
completes its live test.

## ViewSonicController

- Rust package: `openrustygb-driver-viewsonic-monitor`
- Devices: ViewSonic XG270QG, XG271QG, and XG270QC; XG270QG/XG271QG share the QG protocol while XG270QC uses the QC protocol
- Exact detector parity: XG270QG `0416:5020`, interface `0`, usage `FF00:0001`; XG271QG `0543:A004`, interface `0`, usage page `0001` with native wildcard usage; XG270QC `0543:A002`, interface `0`, usage `0001:0000`
- Preserved model: monitor with two single-LED zones named `Base` and `Rear`, with matching LED names and no Direct mode
- Preserved QG modes/order: Off `00`, Custom `01`, Rainbow Wave `07`, Breathing `02`, Waterfall `12`, Elite `0A`; Custom/Breathing/Elite use the two per-zone colors and non-color modes transmit zero RGB
- Preserved QC modes/order: Off `00`, Static `01`, Breathing `02`, Rainbow `07`, Warp Speed `06`, Stack `09`; Static/Breathing/Stack use the two per-zone colors and non-color modes transmit zero RGB
- Preserved output: QG sends the native 32-byte HID feature report; QC sends the native 167-byte feature report. Both begin with report ID `02`, encode Base at bytes `1..7`, Rear at bytes `8..14`, retain the fixed `0A` fields and end marker `01` at byte `15`, and zero-fill the remaining payload
- Preserved dormant QC controller behavior: Music maps zone values `12/13` and Music Pulse maps `12/14`; these serializers exist for controller parity but the modes remain unadvertised exactly as upstream
- Safety boundary: `probe-viewsonic-monitor` only enumerates HID metadata and explicitly opens no device and writes no report. QG/QC hardware-effect commands require `--confirm-persistent-write` because upstream marks the advertised effects automatic-save; ambiguous endpoints are refused. No ViewSonic hardware write was performed during this migration
- Verification: exact matcher positives/negatives including the XG271QG wildcard-usage rule, QG/QC byte-exact packet goldens and length/tail checks, non-color RGB zeroing, dormant music remapping, mode ordering/topology metadata, feature-dispatch and transport-failure fake transports, focused format/Clippy/tests, read-only app probe integration, guarded persistent command wiring without execution
- Deleted native files: `ViewSonicControllerDetect.cpp`, `XG270QG/VS_XG270QG_Controller.cpp`, `XG270QG/VS_XG270QG_Controller.h`, `XG270QG/RGBController_XG270QG.cpp`, `XG270QG/RGBController_XG270QG.h`, `XG270QC/VS_XG270QC_Controller.cpp`, `XG270QC/VS_XG270QC_Controller.h`, `XG270QC/RGBController_XG270QC.cpp`, `XG270QC/RGBController_XG270QC.h`

The read-only probe found no compatible ViewSonic monitor lighting endpoint and
opened no device. No lighting or persistent write was executed. The family
remains release-blocked by the global hardware-evidence policy until a matching
device completes its live test.

## YeelightController

- Rust package: `openrustygb-driver-yeelight`
- Devices: settings-defined Yeelight network lights from the `YeelightDevices` settings collection, preserving `ip`, optional `host_ip`, and optional `music_mode`
- Preserved configuration/model: TCP control port `55443`; one `RGB Light` single-LED zone and LED; standard devices expose one `Static` per-LED mode while music-mode devices expose one `Direct` per-LED mode
- Preserved initialization: native detection powers the device on with `set_power` parameters `on`, `sudden`, `0`, `2`; the Rust serializer retains that exact JSON/CRLF/trailing-NUL wire image but the configuration-only probe intentionally performs no initialization write
- Preserved color protocol: RGB packs as `00RRGGBB`; brightness is the truncated integer percentage of the maximum RGB channel; updates use one-frame `start_cf` payload `50,1,<rgb>,<brightness>` rather than `set_rgb`
- Preserved normal/music transport split: normal control writes use a fresh TCP/55443 connection and include the native trailing NUL after CRLF; music-stream updates use CRLF without NUL
- Preserved music-mode lifecycle: local TCP server port search begins at `55444`, `set_music` advertises the configured host IP or an automatically selected local control-socket address, then the bulb reverse-connects and Direct updates use that accepted stream
- Safety boundary: `probe-yeelight <IP> <HOST-IP|auto> <standard|music>` reports configuration only and opens no socket; standard and music update commands require `--confirm-reversible-write`; no live network or hardware write was executed during migration
- Verification: byte-exact power, music-mode, normal color, and music color JSON goldens; RGB/brightness truncation tests; settings/port and metadata tests; stream failure propagation; focused rustfmt/strict Clippy/tests; guarded app wiring
- Deleted native files: `YeelightController.cpp`, `YeelightController.h`, `YeelightControllerDetect.cpp`, `RGBController_Yeelight.cpp`, `RGBController_Yeelight.h`

No Yeelight socket was opened and no lighting or persistent hardware write was
executed during this contraction. The family remains release-blocked by the
global hardware-evidence policy until a configured Yeelight completes its live test.

## E131Controller

- Rust package: `openrustygb-driver-e131`
- Devices: settings-defined E1.31 / Streaming ACN LED endpoints; configured devices are grouped when their destination strings match and their native hard-coded 512-channel universe spans overlap
- Preserved configuration: defaults are start channel `1`, start universe `1`, universe size `512`, and keepalive disabled; the detector's grouping calculation intentionally continues to use 512 channels even when a configured `universe_size` differs
- Preserved model: one linear zone per configured device, one LED name per configured RGB pixel, one Direct per-LED mode, native single-device/group naming, and native unicast/multicast location text
- Preserved output: UDP port `5568`; byte-exact libe131 root/framing/DMP fields, ACN packet identifier, priority `100`, zero CID/source-name/start code, `126 + universe_size` wire bytes, and multicast destination `239.255.<universe-high>.<universe-low>`
- Preserved RGB behavior: start channel/universe and configurable universe size are honored; RGB triples may continue across universe boundaries without reordering; overlapping configured zones share the same persistent universe packet, so a later configured device may overwrite channels written by an earlier device exactly as upstream
- Preserved lifecycle contract: every attempted universe send advances that packet's wrapping sequence number; the minimum positive configured keepalive is retained together with the native `0.95f` resend threshold and half-delay polling cadence for long-running hosts
- Safety boundary: `probe-e131` only validates/configures packet destinations and explicitly opens no socket; `set-e131` requires `--confirm-reversible-write`; no persistent-write path exists or was executed
- Safety correction: invalid zero-LED, channel, universe-size, universe-number, overflow, and color-count configurations are rejected before any socket is opened instead of allowing invalid native arithmetic or packet indexing
- Verification: libe131 header/length golden, RGB cross-universe continuation, overlapping-channel overwrite, detector grouping, keepalive timing, sequence wrap, multicast mapping, invalid-config tests, read-only executable probe, app guard test, focused driver Clippy/tests
- Deleted native files: `E131ControllerDetect.cpp`, `RGBController_E131.cpp`, `RGBController_E131.h`

No E1.31 lighting datagram or persistent hardware write was executed during this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a configured receiver completes its live test.

## DDPController

- Rust package: `openrustygb-driver-ddp`
- Devices: settings-defined Distributed Display Protocol endpoints; configured devices sharing the same destination host and UDP port are grouped into one controller, while empty hosts and zero-LED settings entries are ignored by detection
- Preserved configuration/model: default UDP port `4048`; one linear zone per configured device; Direct per-LED RGB with brightness `0..100`; native single-device/group naming and `DDP: host:port` location text
- Preserved output: 10-byte DDP v1 header (`41`, four-bit sequence, RGB-simple type `01`, destination ID `01`), big-endian byte offset and payload length, RGB payloads chunked at exactly 1440 bytes / 480 pixels, and one UDP destination per configured host/port
- Preserved update behavior: brightness uses the native floating-point scale and unsigned-byte truncation; all device/chunk packets in one update share a sequence value, then the controller counter increments once while only its low four bits are transmitted
- Preserved lifecycle contract: keepalive defaults to 1000 ms with the native 100 ms polling cadence; zero disables keepalive; resends rebuild the last color frame using the current sequence value and do not increment the sequence counter
- Safety boundary: `probe-ddp` validates and reports a configured target without opening a socket; `set-ddp` requires `--confirm-reversible-write`; no persistent-write path exists and no network lighting write was executed during migration
- Safety correction: invalid direct construction with empty hosts, zero LEDs, arithmetic overflow, mismatched color counts, or brightness above 100 is rejected before socket creation
- Verification: detector grouping test, byte-exact header/RGB golden, 1440-byte fragmentation and offset golden, sequence masking/wrap behavior, native brightness truncation, keepalive timing/reuse, metadata/validation tests, strict reversible-write guard, focused driver Clippy/tests
- Deleted native files: `DDPController.cpp`, `DDPController.h`, `DDPControllerDetect.cpp`, `RGBController_DDP.cpp`, `RGBController_DDP.h`

No DDP datagram or persistent hardware write was executed during this contraction.
The family remains release-blocked by the global hardware-evidence policy until a
configured receiver completes its live test.

## DygmaRaiseController

- Rust package: `openrustygb-driver-dygma-raise`
- Device: Dygma Raise split mechanical keyboard
- Exact detection: USB serial VID `1209`, PID `2201`; native detection enumerates every matching serial port and opens each at `115200` baud with the common 8N1/no-flow-control defaults
- Preserved model: keyboard named `Raise`, vendor `Dygma`, description `Dygma Raise Split Mech KB`; Direct mode value `0`; three zones named `Keyboard`, `Underglow`, and `Neuron` containing 69, 62, and one LEDs respectively
- Preserved layout: the exact 6x14 ISO keyboard matrix and 11x14 underglow matrix, including native sparse `NA` positions and all 69 keyboard key labels; underglow LEDs remain identically named `Underglow`, followed by one `Neuron` LED
- Preserved output: one ASCII serial command beginning `led.theme`, followed by decimal `R G B` values for all 132 LEDs in model order and a final newline; Direct zone/single-LED updates remain whole-frame writes
- Safety correction: the maximum all-`255` frame is serialized as the intended complete 1594-byte command including its newline instead of reproducing the native fixed 1593-byte buffer's one-byte overrun; invalid color counts and short serial writes are rejected
- Safety boundary: `probe-dygma-raise` performs USB serial enumeration only and never opens a port; `set-dygma-raise` requires `--confirm-reversible-write`, refuses ambiguous multiple matches, and exposes no persistent-write path
- Verification: exact VID/PID/baud constants, decimal command golden, maximum-length regression, invalid-count and short-write tests, exact matrix coverage, model/location parity, focused strict Clippy/tests, and read-only app integration
- Deleted native files: `DygmaRaiseController.cpp`, `DygmaRaiseController.h`, `DygmaRaiseControllerDetect.cpp`, `RGBController_DygmaRaise.cpp`, `RGBController_DygmaRaise.h`

No Dygma Raise serial port was opened and no lighting or persistent hardware write
was executed during this contraction. The family remains release-blocked by the
global hardware-evidence policy until a matching keyboard completes its live test.

## EspurnaController

- Rust package: `openrustygb-driver-espurna`
- Device: settings-defined Espurna RGB light using TCP/HTTP
- Detection parity: the native detector reads `EspurnaDevices.devices[]`, accepting `ip`, `port` (string or numeric in the settings layer), and `apikey`; it performs no network discovery or reachability test and creates one controller for each configured entry
- Preserved model: Light device named `Espurna`, description `Espurna Device`, one Direct mode value `0`, one single `RGB Light` zone, and one `RGB Light` LED with per-LED direct color
- Preserved location: `TCP: <host>:<port>`
- Preserved output: one TCP connection to the configured host/port, followed by the exact request `GET /api/rgb?apikey=<key>&value=%23RRGGBB HTTP/1.1\r\nHost: <host>\r\n\r\n`, using uppercase two-digit RGB hex, then connection close; no response parsing exists upstream
- Safety correction: host, port, and API key must be non-empty before a connection can be attempted, replacing upstream null/empty C-string behavior with deterministic validation
- Safety boundary: `probe-espurna` is configuration-only and explicitly opens no socket; `set-espurna` requires `--confirm-reversible-write`; no persistent-write path exists and no network/hardware write was executed during migration
- Verification: configured-target/location tests, invalid-field tests, byte-exact HTTP request golden, transport-error propagation, native single-light model-shape test, focused format/Clippy/tests, app command/probe wiring, and strict reversible-write guard test source integration
- Deleted native files: `EspurnaController.cpp`, `EspurnaController.h`, `EspurnaControllerDetect.cpp`, `RGBController_Espurna.cpp`, `RGBController_Espurna.h`

No Espurna network connection or lighting write was executed during this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a configured receiver completes its live test.

## GoveeController

- Rust package: `openrustygb-driver-govee`
- Devices: settings-defined Govee LAN lighting devices from `GoveeDevices.devices[]`; each configured `ip` remains one controller target
- Preserved discovery contract: multicast `239.255.255.250`, scan send port `4001`, receive port `4002`, byte-exact NUL-terminated `scan` JSON, response filtering by configured IP, and extraction of SKU plus BLE/WiFi hardware/software versions. The app probe is intentionally configuration-only and does not transmit the discovery datagram during validation
- Preserved device output: UDP port `4003`; Static uses NUL-terminated `colorwc` JSON with RGB and string Kelvin `"0"`; Direct emits the native Razer enable payload followed by the `BB <len> B0 01 <count> RGB... XOR` payload, Base64-wrapped in `razer` JSON, truncating to 255 LEDs exactly as upstream
- Preserved lifecycle contract: native Razer disable payload is retained; direct keepalive timing remains represented as a 30-second stale threshold with 10-second polling cadence
- Preserved topology: known SKU table is `H6022=132/12-wide matrix`, `H612F=12`, `H619A=20`, `H70B1=20`, `H607C=174`; unknown SKUs fall back to a resizable 20-LED linear zone with native 0..255 resize bounds. H6022 keeps the bottom-up alternating serpentine matrix mapping
- Preserved model: Light device named `Govee <SKU>`, vendor `Govee`, description `Govee Device`; Static mode value `1` with one mode-specific color and Direct mode value `0` with per-LED color
- Safety boundary: `probe-govee` only validates/reports the configured target and opens no socket; `set-govee-static` and `set-govee-direct` require `--confirm-reversible-write`; no persistent-write path exists and no Govee network command was executed during migration validation
- Verification: scan constants/packet golden, IP-filtered response parsing/version metadata, Static JSON golden, enable/disable Base64 goldens, Direct payload length/RGB/XOR/Base64 framing, 255-LED truncation, known/fallback topology, H6022 matrix mapping, model metadata, 8/8 focused driver tests, strict driver Clippy, and app reversible-guard source integration. Shared app compilation was temporarily blocked by concurrent incomplete `philips-wiz` edits outside this family
- Deleted native files: `base64.hpp`, `GoveeController.cpp`, `GoveeController.h`, `GoveeControllerDetect.cpp`, `RGBController_Govee.cpp`, `RGBController_Govee.h`

No Govee multicast scan, UDP lighting datagram, or hardware write was executed
during this contraction. The family remains release-blocked by the global
hardware-evidence policy until a configured device completes live validation.

## TrustController

- Rust package: `openrustygb-driver-trust-gxt`
- Devices: Trust GXT 114 and Trust GXT 180 gaming mice
- Exact matches: GXT 114 is HID `145F:026D`, interface `1`, usage `FF00:0001`; GXT 180 is HID `145F:0248`, interface `1`, usage `FFA0:0001`
- Detection parity: GXT 114 preserves the native post-open read-only feature-report liveness test using report ID `04` and accepts only a positive-length response; GXT 180 requires only the exact registered endpoint identity
- Preserved GXT 114 model: one Mouse zone, one zero-based `LED 0`, Static `28`, Breathing `22`, and Blink `42`; Static brightness is `12..A2`, Breathing/Blink speed is `12..62`, and all modes are automatic-save
- Preserved GXT 114 output: zeroed 154-byte feature report with ID `04`, native constant bytes and `80`/`FF` tables, mode at byte 93, brightness-or-speed at byte 96, RGB at bytes 103-105, and trailing ASCII `X01010`
- Preserved GXT 180 model: one Mouse zone, one `LED 1`, Static `01`, Breathing `02`, ColorShift `03`, and Off `04`; brightness is `0..5`, the native reversed speed metadata remains `10..0`, and all modes are automatic-save
- Preserved GXT 180 output: zeroed 64-byte feature report beginning `03 06 BB AA 2A 00 0A`, RGB at bytes 8-10 for non-Off modes, mode at byte 11, brightness at byte 13, and speed at byte 14; Off leaves RGB bytes zero
- Safety boundary: both lighting commands require `--confirm-persistent-write` because upstream marks every mode automatic-save; GXT 114 additionally reruns its liveness read before any write; ambiguous exact matches are refused. No hardware write was executed during this migration
- Verification: both exact matcher positive/negative tests, GXT 114 read-only liveness test, byte/offset goldens for both protocols, mode-specific brightness/speed validation, Off blackout behavior, submodel metadata differences, feature-send dispatch test, app persistent-guard parser test, and read-only executable probe integration
- Deleted native files: `TrustControllerDetect.cpp`, `TrustGXT114Controller.cpp`, `TrustGXT114Controller.h`, `RGBController_TrustGXT114.cpp`, `RGBController_TrustGXT114.h`, `TrustGXT180Controller.cpp`, `TrustGXT180Controller.h`, `RGBController_TrustGXT180.cpp`, `RGBController_TrustGXT180.h`

Physical Trust GXT 114/GXT 180 hardware was not present for this contraction.
No persistent hardware write was executed. The family remains release-blocked
by the global hardware-evidence policy until a matching device completes its
live test.

## SonyGamepadController

- Rust package: `openrustygb-driver-sony-gamepad`
- Devices: Sony DualShock 4 v1 (`054C:05C4`), DualShock 4 v2 (`054C:09CC`), DualShock 4 wireless receiver (`054C:0BA0`), DualSense (`054C:0CE6`), and DualSense Edge (`054C:0DF2`); the native detector constrains only VID/PID
- Preserved DualShock 4 connection detection: request feature report `02`, then inspect at most five input reports and classify Bluetooth only when report ID `11` is observed; transport errors now fail deterministically instead of allowing unchecked native data
- Preserved DualShock 4 output: USB uses the exact 11-byte `05 07 ... RR GG BB 00 00` lightbar report; Bluetooth uses the native `A2 11 C0 00 07 ...` signed image, strips the `A2` byte for HID output, and stores the standard IEEE CRC-32 over the first 75 signed bytes in little-endian form at output bytes 74..77
- Preserved DualSense model: Lightbar plus five Player LEDs; Direct `01`, Mic Off (Direct) `00`, and Mic Pulse (Direct) `02`; brightness `0..2`; Bluetooth naming retains the native ` (BT)` suffix when interface number is `-1`
- Preserved DualSense output: USB is the exact 48-byte `02 0F 55` report; Bluetooth is the exact 78-byte `31 02 0F 55` report with the `A2` CRC prefix included only in checksum input. Lightbar RGB remains at native offsets, brightness is encoded as `2 - value`, and the five player colors are reduced to the native on/off bit mask beginning with bit `20`
- Safety boundary: `probe-sony-gamepad` only enumerates HID metadata and never opens a device. DualShock 4 and DualSense writes require `--confirm-reversible-write`; the app validates settings and refuses ambiguous endpoints before writing, and no persistent-write path exists
- Verification: all five detector IDs and negative cases, DualShock 4 feature/five-read classification, standard CRC vector, byte-exact USB/Bluetooth report goldens for both controller generations, brightness/player-mask validation, model metadata, exact report-size dispatch, app guard test, focused Clippy/tests, app compilation, and executable read-only probe
- Deleted native files: `SonyGamepadControllerDetect.cpp`, all four `SonyDS4Controller`/`RGBController_SonyDS4` source/header files, and all four `SonyDualSenseController`/`RGBController_SonyDualSense` source/header files

No supported Sony gamepad endpoint was present during the read-only probe. The
probe opened no device and wrote no report. The family remains release-blocked
by the global hardware-evidence policy until matching hardware completes its
live validation.

## ElgatoLightStripController

- Rust package: `openrustygb-driver-elgato-light-strip`
- Device: configured Elgato Light Strip network target on TCP port `9123`, settings key `ElgatoLightStripDevices`
- Preserved discovery/configuration model: native detection is settings-driven by configured `ip` entries rather than broadcast discovery; location remains `IP: <target>`
- Preserved accessory metadata exchange: exact NUL-terminated `GET /elgato/accessory-info HTTP/1.1` request plus extraction of `firmwareVersion`, `serialNumber`, and `displayName`
- Preserved model: LED strip, Direct mode value `0`, one single-LED `Lightstrip` zone/LED, brightness `0..100`, per-LED color
- Preserved color conversion/output: native integer RGB-to-HSV conversion, achromatic hue clamped to `360`, saturation clamped to `100`, exact key-sorted JSON body, NUL-terminated `PUT /elgato/lights HTTP/1.1` request, and 150 ms pre-write pacing
- Safety correction: the native controller leaves its brightness field uninitialized and sends color before storing the new brightness. Rust models the one-update ordering with a deterministic initial brightness of `100`; the one-shot CLI validates and sends the requested `0..100` brightness directly, eliminating undefined first-update state
- Safety boundary: `probe-elgato-light-strip <ip-or-hostname>` reports the configured target without opening a socket; writes require `--confirm-reversible-write`; no persistent-write path exists and no network write was executed during migration
- Verification: settings/location test, byte-exact accessory GET and light PUT requests including trailing NUL, accessory metadata parser, RGB/HSV clamp goldens, native brightness-order state test, transport failure propagation, model metadata, app reversible-write guard, focused rustfmt/Clippy/tests
- Deleted native files: `ElgatoLightStripController.cpp`, `ElgatoLightStripController.h`, `ElgatoLightStripControllerDetect.cpp`, `RGBController_ElgatoLightStrip.cpp`, `RGBController_ElgatoLightStrip.h`

No Elgato Light Strip network request or lighting write was executed during this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a configured physical device completes its live validation.

## LIFXController

- Rust package: `openrustygb-driver-lifx`
- Device: settings-defined LIFX globe or strip, settings key `LIFXDevices`, UDP port `56700`, configured by `ip`, `name`, `multizone`, and `extended_multizone`
- Preserved model: Light device named `LIFX <configured name>`, vendor `LIFX`, description `LIFX Device`, one Direct mode with per-LED color; one `RGB Light` LED for single-zone targets or linear `RGB Light Strip` with `LED 0..N-1` for multizone targets
- Preserved protocol header: 36-byte LAN header, protocol `1024`, addressable bit set, source `2`, zero target, response/ack flags cleared, packet type at offset `32`, and deterministic wrapping sequence beginning at `1`
- Preserved color conversion: upstream integer RGB-to-HSV conversion followed by native integer HSBK scaling (`hue * (65535/360)`, saturation/value `* (65535/256)`) and Kelvin `3500`, including the achromatic unsigned-hue behavior
- Preserved output paths: packet `102` for single-zone SetColor, packet `501` for legacy per-zone SetColorZones with apply `1`, packet `510` for fixed 700-byte extended multizone output with up to 82 HSBK entries, and packet `502`/validated `503` response for zone-count discovery
- Safety corrections: native `sequence` and legacy color cache are uninitialized in C++; Rust initializes sequence deterministically and one-shot CLI legacy writes send all requested zones rather than depending on undefined cache contents. Extended writes reject more than 82 colors rather than overflowing the native fixed payload
- Safety boundary: `probe-lifx` is configuration-only and opens no socket; `set-lifx` requires `--confirm-reversible-write`; no network request or hardware write was executed during migration
- Verification: exact header/sequence test, HSBK scaling goldens, single/legacy/extended packet offset tests, extended bounds test, strict StateZone response test, topology metadata test, focused rustfmt/strict Clippy/8 driver tests, app command integration, xtask family/detector entries, native deletion after focused parity validation
- Deleted native files: `LIFXController.cpp`, `LIFXController.h`, `LIFXControllerDetect.cpp`, `RGBController_LIFX.cpp`, `RGBController_LIFX.h`

No LIFX UDP socket was opened and no lighting write was executed during this
contraction. The family remains release-blocked by the global hardware-evidence
policy until a configured physical device completes live validation.

## NanoleafController

- Rust package: `openrustygb-driver-nanoleaf`
- Device: settings-defined Nanoleaf panels on HTTP API v1, settings key `NanoleafDevices`, requiring configured `ip`, `port`, and `auth_token`
- Preserved model discovery contract: constructor GET `/api/v1/<token>` supplies name, serial, manufacturer, firmware, model, current brightness/effect, effects list, and panel IDs; supported external-control models remain Light Panels `NL22`, Canvas `NL29`, Shapes `NL42`, and Lines `NL59`
- Preserved RGB model: Light device, Direct mode first with per-panel color, dynamic effect modes from the device with brightness `0..100`, one linear `Nanoleaf Layout` zone, and LED names equal to panel IDs
- Preserved direct protocols: NL22 uses external-control v1 with one-byte panel count/IDs and 7-byte panel records; Canvas/Shapes/Lines use v2 with big-endian 16-bit count/IDs, 8-byte panel records, and UDP port `60222`
- Preserved control actions: start external control via PUT `/effects`, select an effect via PUT `/effects`, set brightness via PUT `/state`; pairing POST `/api/v1/new` and unpair DELETE `/api/v1/<token>` are modeled but are not exposed by migration validation commands
- Safety boundary: the app probe is configuration-only and opens no socket; reversible mode/color commands require `--confirm-reversible-write`; pairing/unpairing are intentionally not exercised because they mutate device authorization state; no network/hardware write was executed during migration
- Verification: exact model-to-protocol mapping, byte-exact v1/v2 UDP frames, panel/color validation, HTTP action serialization, model metadata, focused rustfmt/Clippy/tests, app guard integration, xtask inventory, and native deletion after parity tests
- Deleted native files: `NanoleafController.cpp`, `NanoleafController.h`, `NanoleafControllerDetect.cpp`, `RGBController_Nanoleaf.cpp`, `RGBController_Nanoleaf.h`

## KasaSmartController

- Rust package: `openrustygb-driver-kasa-smart`
- Devices: settings-defined Kasa Smart color bulbs and light strips on TCP port `9999`, settings key `KasaSmartDevices`, preserving configured `ip` plus `name`
- Preserved initialization: guarded runtime use sends the exact `{"system": {"get_sysinfo": {}}}` query, accepts `type` or `mic_type`, requires case-insensitive `smartbulb`, rejects `is_color` when present and not `1`, and requires `model`, `sw_ver`, and `deviceId`
- Preserved model classification: `KL420` models are KL420 strips, other `KL4` models are LED strips, and remaining accepted smart bulbs are Light devices; location remains `IP: <target>` and version remains `<model> <sw_ver>`
- Preserved modes/layout: one single `RGB Light` LED/zone; Direct `00` and Off `01` for all accepted devices; KL420 additionally exposes Rainbow `02` between Direct and Off
- Preserved wire protocol: four-byte big-endian plaintext length plus Kasa rolling XOR initialized at `AB`; response rolling-XOR decryption; exact smart-bulb versus light-strip Direct/Off JSON commands and exact KL420 Rainbow effect JSON
- Preserved color conversion: upstream integer RGB-to-HSV arithmetic, undefined grayscale hue normalized to `0`, saturation/value scaled to integer `0..100`, and RGB black is emulated by sending the device-type-specific Off command
- Safety corrections: Rust uses the protocol-defined four-byte frame prefix rather than native `sizeof(unsigned long)` send-length behavior that can over-read the four-byte allocation on platforms where `unsigned long` is wider; responses are length-bounded and read exactly rather than relying on native unchecked cumulative reads
- Safety boundary: `probe-kasa-smart <ip-or-hostname> <name>` is configuration-only and explicitly opens no socket; `set-kasa-smart` requires `--confirm-reversible-write`; no persistent-write path exists and no network/hardware write was executed during migration
- Verification: configured-target/location test, XOR framing golden and round-trip, system-info type/model/color classification positives and negatives, exact command constants, native HSV/black-Off behavior, response framing/short-read tests, mode/device metadata, focused rustfmt/Clippy/tests, app guarded command/probe source integration
- Deleted native files: `KasaSmartController.cpp`, `KasaSmartController.h`, `KasaSmartControllerDetect.cpp`, `RGBController_KasaSmart.cpp`, `RGBController_KasaSmart.h`

No Kasa Smart network connection, system-info query, lighting command, or persistent
hardware write was executed during this contraction. The family remains
release-blocked by the global hardware-evidence policy until a configured physical
device completes its live validation.

## CherryKeyboardController

- Rust package: `openrustygb-driver-cherry-keyboard`
- Devices: 25 Cherry keyboard product IDs under VID `046A`, including MX BOARD 1.0/2.0S/3.0S/8.0/10.0/10.0N, G80-3000/G80-3000N, MV BOARD 3.0, and CCF variants
- Match: exact VID/PID plus interface `1` and usage page `FF1C`; native detector does not constrain usage
- Preserved model: one 6x21 Keyboard matrix zone with 126 logical LEDs and original matrix indexing; Custom plus all upstream hardware modes, including product-gated unofficial modes
- Preserved settings: brightness raw range `0..4`; speed raw range `4..0` with native default `2`; random-color flag and mode RGB bytes
- Output uses 64-byte HID reports with ID `04`. Begin and End surround seven 54-byte custom-color chunks with little-endian offsets. A mode change uses the single parameter packet. Each report waits up to two seconds for input. The driver stops on a timeout or transfer error and attempts End once if Begin was fully written. End cannot undo a partial onboard change.
- After a timeout or read error, a late reply could belong to an earlier command. The driver reports End as unconfirmed in that case and retains the original error. If End also fails, it reports both errors. No write is retried.
- Checksum parity: reproduces the pinned implementation's signed-`char` additive checksum semantics over bytes 3..63 rather than silently changing high-bit color behavior
- Safety boundary: all lighting changes require `--confirm-persistent-write` because upstream marks every exposed Cherry mode, including Custom, as automatic-save; probe is enumeration-only and never opens a device
- Verification: all 25 exact endpoint matches plus interface negative, mode packet golden, checksum validation, seven custom-color chunk offsets, model-shape test, focused tests and strict Clippy
- Deleted native files: `CherryKeyboardController.cpp`, `CherryKeyboardController.h`, `CherryKeyboardControllerDetect.cpp`, `RGBController_CherryKeyboard.cpp`, `RGBController_CherryKeyboard.h`

Physical Cherry hardware was not present for this contraction. The read-only probe path performs enumeration only and no hardware write was executed. The family remains release-blocked by the global hardware-evidence policy until a matching device completes its live test.

## KeychronKeyboardController

- Rust package: `openrustygb-driver-keychron-keyboard`
- Device: Keychron K3 V2 Optical RGB, preserving the native exact HID registration `05AC:024F`, interface `0`, usage page `0001`, usage `0006`
- Preserved lifecycle: feature-report protocol uses report ID `00`, 64-byte payloads / 65-byte reports, 10 ms pacing after every feature write and feature read, explicit customization on/off acknowledgement, special-effect-page acknowledgement, communication-end acknowledgement, and final effect-start command
- Preserved mode model: Custom plus all 20 native hardware effects (`01..13`, Off `80`), raw brightness and speed ranges `0..15`, random-color selector, mode RGB, direction byte, and automatic-save semantics
- Preserved transaction shape: five 4-effect definition pages, three empty pages, nine 64-byte customization pages backed by the native 576-byte `80 RR GG BB` color buffer, one selected-effect page, then communication-end and effect-start; the K3 V2 84-key matrix and native LED-sequence offsets are retained
- Safety boundary: because upstream marks every exposed mode as automatic-save, lighting changes are available only through `--confirm-persistent-write`; `probe-keychron-keyboard` is HID-enumeration-only and does not open the device
- Verification: exact matcher, 84-key topology, 22-write transaction shape, native custom-color offset mapping, bounds validation, focused rustfmt/tests/strict Clippy, plus shared app check where not blocked by concurrent work
- Deleted native files after focused parity validation: `KeychronKeyboardController.cpp`, `KeychronKeyboardController.h`, `KeychronKeyboardControllerDetect.cpp`, `RGBController_KeychronKeyboard.cpp`, `RGBController_KeychronKeyboard.h`

No Keychron hardware write was executed during this contraction. Physical hardware evidence remains a release blocker until a matching device completes live validation.

## PhilipsWizController

- Rust package: `openrustygb-driver-philips-wiz`
- Devices: settings-defined Philips Wiz lights, settings key `PhilipsWizDevices`, using configured `ip`, optional cool/warm-white flags, and selected white strategy; UDP control port remains `38899`
- Preserved metadata discovery: native NUL-terminated `{"method":"getSystemConfig"}` request and parsing of `fwVersion`, `moduleName`, and `mac`; the app probe remains configuration-only and opens no socket during migration validation
- Preserved model: `Philips Wiz` Light with one `RGB Light` LED/zone, Direct plus the native 32 scene IDs on module names containing `RGB`, brightness `10..100` with default `100`, and native scene ordering/names
- Preserved color behavior: Average white uses the mean RGB level; Minimum uses the minimum channel and subtracts it from RGB only when a white channel is enabled; disabled white channels serialize zero; all-zero output uses `state:false`
- Preserved wire protocol: compact key-sorted NUL-terminated `setPilot` JSON for direct RGB/white/brightness and scene ID/brightness updates
- Safety boundary: direct and scene commands require `--confirm-reversible-write`; no discovery or lighting datagram was sent during validation
- Verification: configuration/location, system-config parser/request, byte-exact Average/Minimum/black/scene JSON, native mode metadata/order, command range validation, focused rustfmt/tests/strict Clippy, app compilation and guarded command tests
- Deleted native files: `PhilipsWizController.cpp`, `PhilipsWizController.h`, `PhilipsWizControllerDetect.cpp`, `RGBController_PhilipsWiz.cpp`, `RGBController_PhilipsWiz.h`

No Philips Wiz network or hardware write was executed during this contraction. The family remains release-blocked by the global hardware-evidence policy until a configured physical device completes live validation.

## LinuxLEDController

- Rust package: `openrustygb-driver-linux-led`
- Devices: Linux settings-defined sysfs LEDs, settings key `LinuxLEDDevices`, preserving configured `name`, separate red/green/blue directory paths, or one multicolor `rgb_path`
- Preserved model: configured-name LED strip, one Direct per-LED mode, one `RGB Light` single-LED zone, description `Linux Sysfs LED Device`, and native location formatting (`R/G/B` CRLF lines or the multicolor path)
- Preserved separate-channel output: decimal values are written to each `<path>brightness` attribute and an input channel value of zero is raised to one exactly like the pinned phone-LED workaround
- Preserved multicolor output: write decimal `255` to `<rgb_path>brightness`, then write `R G B` decimal triplet to `<rgb_path>multi_intensity`, retaining true zero components
- Safety boundary: `probe-linux-led` reports configured paths without opening sysfs files; `set-linux-led` requires `--confirm-reversible-write`; no real sysfs lighting attribute was written during validation
- Verification: location/zero-floor and multicolor serialization goldens, temporary-file write tests for both layouts, model metadata, focused rustfmt/tests/strict Clippy, app compilation and guard test
- Deleted native files: `LinuxLEDControllerDetect_Linux.cpp`, `LinuxLEDController_Linux.cpp`, `LinuxLEDController_Linux.h`, `RGBController_LinuxLED_Linux.cpp`, `RGBController_LinuxLED_Linux.h`

No physical Linux LED sysfs attribute was opened or written during this contraction. The family remains release-blocked by the global hardware-evidence policy until compatible hardware completes live validation.

## HyperXMouseController

- Rust package: `openrustygb-driver-hyperx-mouse`
- Devices: HyperX Pulsefire Surge, FPS Pro, Core, Dart wired/wireless, Raid, and Haste, including the HP VID/PID variants registered upstream
- Detector parity: Surge `0951:16D3` / `03F0:0490` use interface `1`, usage page `FF01`; FPS Pro `0951:16D7` and Core `0951:16DE` / `03F0:0D8F` use the same endpoint constraints; Dart wireless `0951:16E1` / `03F0:068E` use interface `2`, page `FF00`; Dart wired `0951:16E2` / `03F0:088E` use interface `1`, page `FF13`; Raid `0951:16E4` additionally requires usage `0001`; Haste preserves the native Windows and non-Windows interface/page/usage registration differences
- Preserved FPS Pro/Core output: exact 264-byte feature report `07 0A <RGB> ... A0`, one Logo LED, Direct `FFFF`, and the actual native 50 ms refresh threshold with 10 ms keepalive polling
- Preserved Surge output: exact 264-byte `07 14` feature report, 32 red/green/blue planes plus the final Logo RGB triplet, 32-LED `LED Strip` plus `Logo`, and 50 ms/10 ms refresh timing. The native profile-selection and profile-brightness feature serializers are retained for controller-protocol parity even though the upstream RGB wrapper never exposes those paths
- Preserved Haste output: native 65-byte `04 F2` setup feature report followed by the `81 <RGB>` feature report, one Logo LED, Direct `FFFF`, and the native 50 ms refresh threshold with 10 ms polling
- Preserved Raid output: native 264-byte `07 0A <scroll RGB> <logo RGB> A0` feature report with 10 ms post-write pacing, Scroll Wheel and Logo zones, and the one-second refresh threshold. The upstream brightness range `0..100` remains metadata-only because the native RGB wrapper never serializes brightness and its declared `SetBrightness` path has no implementation
- Preserved Dart modes/output: Direct `00`, Breathing `20`, Spectrum Cycle `12`, and Reactive `30`; brightness `0..100`; native reverse-ordered animated speed metadata `100..0` with default `50`; per-zone scroll/logo writes for colored modes and the all-LED selector for Spectrum Cycle; every 65-byte output duplicates RGB at both native triplets and retains the 2 ms pacing
- Persistence boundary: Dart's `DE FF` onboard-memory save is the sole native persistent operation in this family and is exposed only as `save-hyperx-dart --confirm-persistent-write`; direct/effect RAM writes require `--confirm-reversible-write`. No hardware-writing command, including Dart save, was executed during this migration
- Safety boundary: exact color counts are validated before opening hardware, output reports reject short writes, ambiguous endpoint matches are refused, and the executable `probe-hyperx-mouse` path only enumerates HID metadata without opening a device. The native family contains no mouse-button, DPI, polling-rate, or pointer-state control path to migrate
- Verification: every platform-specific detector registration plus negative endpoint fields, byte-exact FPS/Core/Haste/Surge/Raid/Dart packet goldens, Surge color-plane and dormant helper tests, Dart effect/save/settings/short-write tests, native topology/mode metadata, keepalive timing contracts, strict driver Clippy, and 10 focused driver tests. Shared app compilation was temporarily blocked by unrelated concurrent Arctic backend work after HyperX integration
- Deleted native files: `HyperXMouseControllerDetect.cpp` plus all four controller/RGB source-header files under each of `HyperXPulsefireDartController`, `HyperXPulsefireFPSProController`, `HyperXPulsefireHasteController`, `HyperXPulsefireRaidController`, and `HyperXPulsefireSurgeController` (21 native files total)

No HyperX Pulsefire hardware write was executed during this contraction. The family
remains release-blocked by the global hardware-evidence policy until matching
physical hardware completes its live validation.

## MSIVigorController

- Rust package: `openrustygb-driver-msi-vigor-gk30`
- Device: MSI Vigor GK30 keyboard, exact HID `0DB0:0B30`, interface `1`, usage page `FF01`, usage `0001`
- Preserved model: one six-LED `Keyboard` linear zone with zero-based `LED 0` through `LED 5`; modes remain Custom `70`, Static `10`, Off `00`, Breathing `20`, Rainbow `30`, Meteor `40`, Ripple `50`, and Dimming `60` in native order
- Preserved settings: brightness `1..3`; effect speed `1..3`; Rainbow and Meteor retain left/right direction; Breathing retains random or mode-specific color; every upstream mode is automatic-save
- Preserved palette behavior: reproduces the native seven-color quantizer including its integer-division-before-`round` semantics, then packs Custom's six palette indices as high/low nibbles across report bytes 3..5
- Preserved output: exact zeroed eight-byte feature report beginning `07 FF <mode>`; color selector at byte 3, direction at byte 4, speed at byte 5, brightness at byte 6, with native black mode-specific colors and all-black Custom converted to Off; each write retains the native 10 ms post-report pacing
- Safety boundary: `probe-msi-vigor-gk30` performs HID metadata enumeration only and never opens the device; all lighting commands require `--confirm-persistent-write` because upstream marks every exposed mode automatic-save; ambiguous exact matches are refused
- Verification: exact endpoint positive/negative tests, palette quantizer golden, Custom nibble packing, black-to-Off cases for Static/Breathing/Dimming/Custom, Breathing random/specific encoding, direction/speed/brightness offsets, invalid setting rejection, native model metadata, exact feature-send test, focused rustfmt/tests/strict Clippy, app probe/guard integration, and xtask inventory
- Deleted native files: `MSIVigorControllerDetect.cpp`, `MSIVigorGK30Controller.cpp`, `MSIVigorGK30Controller.h`, `RGBController_MSIVigorGK30.cpp`, `RGBController_MSIVigorGK30.h`

No MSI Vigor GK30 hardware write was executed during this contraction. Physical
hardware was not required for the enumeration-only probe path. The family remains
release-blocked by the global hardware-evidence policy until matching hardware
completes live validation.

## ThermaltakeRiingController

- Rust package: `openrustygb-driver-thermaltake-riing`
- Devices: legacy Thermaltake Riing controllers (VID `264A`, PID `1FA5..1FB5`), Riing Quad (`2260..2270` plus `232B`), and Riing Trio (`2135..213F`, `2141..2145`); upstream detectors constrain only VID/PID
- Preserved legacy protocol: 65-byte HID output, init `00 FE 33`, firmware-query wire image `00 33 50`, channel packet `00 32 52 <1..5> <mode+speed>`, GRB payload, 100 ms acknowledgement read, five manually configurable headers with 0..20 LEDs, Direct/Static/Flow/Spectrum/Ripple/Blink/Pulse/Wave and native reversed speed metadata `3..0`
- Preserved Riing Quad protocol: 193-byte init/direct reports, five 0..60 LED headers, GRB payload at byte 5, direct mode `24`, native per-channel persistent buffers including stale trailing bytes when a shorter update follows, and the 3-second keepalive contract exposed to long-lived Rust runtimes
- Preserved Riing Trio protocol: 65-byte init/direct reports, five 1..54 LED headers, GRB data split into 19-LED chunks, minimum two chunks even for short updates, chunk IDs beginning at 1, direct mode `24`, and bytes 5/7 fixed to `03`/`00`
- Safety boundary: `probe-thermaltake-riing` performs HID enumeration only and never opens hardware; lighting commands require `--confirm-reversible-write`; ambiguous same-protocol endpoints are refused; no persistent-write path exists and no hardware write was executed during migration
- Verification: all 51 registered PID identities plus negative vendor/PID cases, exact legacy/Quad/Trio packet goldens, GRB ordering, maximum-size and invalid-setting checks, minimum Trio chunk behavior, exact-write/ack handling, metadata/topology checks, focused tests and strict Clippy, app guard integration
- Deleted native files: detector plus all legacy Riing, Riing Quad, and Riing Trio controller/RGB source and header files under `Controllers/ThermaltakeRiingController`

No Thermaltake Riing hardware write was executed during this contraction. Physical-device evidence remains a release gate.

## EdifierHaloController

- Rust package: `openrustygb-driver-edifier-halo`
- Device/detector parity: Edifier Halo PixelBar HID `2D99:A106`, interface `4`, usage page `FF14`, usage `0001`; one exact physical endpoint produces the native two logical speaker controllers, `Edifier Halo Pixelbar - Light Effects` and `Edifier Halo Pixelbar - Pixel Display`
- Preserved ambient model: one `Light Effects` LED/zone; Breathing `1`, Rainbow `2`, Static `3`, Glittering and colorful `4`, Light-flow `5`, Dynamic Shadows `6`; brightness remains `1..3` mapped to raw `14/28/3C`, speed remains `1..10`, and the native update sequence is power-on command `6B` followed immediately by effect command `6B`
- Preserved screen model: one `Screen Color` zone / `Screen Text` LED; Clock 1..11 retain category `0` with indices `0..10`; Gaming/Work/Study/Cats/Dogs/Buzzwords/Cyberpunk/Spectrum retain UI categories `1..8`; color updates use command `EF` subcommand `03`, clocks use scene subcommand `01`, and UI categories use subcommand `02`
- Preserved wire format: zero-padded 64-byte HID output report beginning `2E AA EC`, command byte at 3, big-endian payload length at 4..5, payload from byte 6, and wrapping 8-bit checksum over bytes 1 through the final payload byte; exact-write failures are surfaced
- Safety boundary: `probe-edifier-halo` performs HID enumeration only and opens no device. Ambient effects require `--confirm-persistent-write` because the upstream ambient modes are automatic-save; screen color/mode commands require `--confirm-reversible-write`. All write paths refuse ambiguous endpoint matches. No hardware write was executed during migration
- Verification: exact IPU matcher positives/negatives, ambient power/effect packet goldens and brightness mapping, screen color/clock/UI packet goldens, invalid range checks, exact-write/short-write behavior, two-logical-controller metadata/topology, focused rustfmt, 7/7 driver tests, strict Clippy, and app guard integration. Shared app compilation was blocked only by unrelated concurrent JGINYUE-v2 work
- Deleted native files: all seven files under `Controllers/EdifierHaloController` after focused parity tests passed

Physical-device evidence remains a release blocker until matching Edifier Halo PixelBar hardware is available.

## RobobloqLightStripController

- Rust package: `openrustygb-driver-robobloq-light-strip`
- Detector parity: Robobloq Monitor Light Strip HID `1A86:FE07`, usage page `FF00`, usage `0001`; upstream leaves interface number unconstrained, and guarded writes refuse ambiguous matching endpoints
- Preserved startup/read lifecycle: packet index starts at `02`; native construction sends `READ_DEVICE_INFO (82)` once, then `Initialize()` sends it again, permanently disables the device's keyboard-driven driver-download URL via `93 00`, sets brightness `F9`, and sets dynamic speed `50`. Device-info requests retain three reply attempts, 10 ms pre-read delay, 1000 ms timed reads, packet-ID matching, and `93 00` no-op retries used to unstick missing replies
- Preserved identity parsing: physical display size at reply byte 8, LED count at 11, three-byte ID at 5..7, eight-byte UUID at 12..19, and firmware version from 21..23. The known 34-inch layout remains 71 LEDs split Right 15 / Top 41 / Left 15; unknown sizes retain one `Light Strip` zone
- Preserved modes/order: Static `FFFE`, Direct `FFFF`, Rainbow Wave `00`, Breathing `01`, Twist `02`, Beat `03`, Twirl `04`, Lemon `05`, Electric `06`, and Off `FFFD`. Dynamic speed remains `0..100` with native wire inversion `100-speed`; brightness metadata remains `1..255`, while the controller method still maps raw value `0` to `1`
- Preserved packet protocol: ordinary commands are 65-byte HID output reports with report ID `00`, payload header `52 42 <len> <packet-index>`, wrapping checksum, optional zero-timeout input drain, and wrapping packet index. Sync Screen uses `53 43`, big-endian total length, command `80`, checksum, 64-byte chunking plus report ID, and 1 ms inter-report pacing
- Preserved Direct compression: per-LED RGB is greedily merged using the native SSE-minimizing adjacent-range algorithm to exactly 34 `(start,R,G,B,end)` tuples for the 71-LED model, then sent as the native multi-report Sync Screen stream. Static keeps the official dummy range, single-LED/range helpers retain one-indexed endpoints, and Off remains exactly `97` followed by full-strip black without an added brightness write
- Safety boundary: `probe-robobloq-light-strip` performs HID metadata enumeration only and opens no device. All lighting commands require `--confirm-persistent-write` because every native controller construction performs the persistent `SET_OPEN_URL 93 00` initialization before the requested lighting operation. No physical HID device was opened and no hardware write was executed during migration
- Verification: exact PU matcher positives/negatives, ordinary packet header/index/checksum golden, device-info offset parsing, timeout/no-op retry behavior, full double-info startup lifecycle, brightness/speed encoding, Off sequence, 34-range merge cardinality, 71-LED three-report Direct framing, metadata/topology checks, focused 10/10 tests, rustfmt, strict Clippy, app guard integration, and xtask inventory/source audit
- Deleted native files after focused parity validation: all seven files under `Controllers/RobobloqLightStripController`

Physical Robobloq hardware evidence remains a release blocker until a matching strip completes live validation.

## AMDWraithPrismController

- Rust package: `openrustygb-driver-amd-wraith-prism`
- Detector parity: AMD Wraith Prism HID `2516:0051`, interface `1`, usage page `FF00`, usage unconstrained exactly like the pinned `REGISTER_HID_DETECTOR_IP` registration
- Preserved model: `AMD Wraith Prism`, vendor `Cooler Master`, cooler device, 17 LEDs split into single `Logo`, single `Fan`, and 15-LED linear `Ring`; native ring hardware IDs remain `08 07 06 05 04 03 02 10 0F 0E 0D 0C 0B 0A 09`
- Preserved modes/order: Direct `FF`, Breathing `01`, Spectrum Cycle `02`, Rainbow Wave `07`, Bounce `08`, Chase `09`, Swirl `0A`; speed remains `0..4`, Spectrum Cycle brightness remains `0..127`, other hardware effects retain `0..255`, and Direct retains the native zero-only brightness metadata
- Preserved read/write lifecycle: every protocol exchange sends one 65-byte HID output report then performs one blocking 64-byte input read; guarded app writes first perform the native firmware query `00 12 20 ...` and parse alternating response bytes `08,0A,...16` until NUL
- Preserved Direct protocol: enable report `41 03`, apply report `51 28 ... E0`, then a two-LED logo/fan `C0 01` packet and a 15-LED ring packet with exact `[LED,R,G,B]` tuples
- Preserved effect protocol: disable Direct with `41 80`; exact fan/logo and ring speed lookup tables; native random-color flag `80`; ring channel remap `51 A0`; ring mode values including Chase `C3` and Swirl `4A`; Rainbow/Bounce halve fan/logo brightness only; logo and fan effect updates precede ring remap/update/apply exactly as upstream
- Safety boundary: `probe-amd-wraith-prism` performs HID metadata enumeration only and opens no device. Direct/effect commands require `--confirm-reversible-write`, refuse ambiguous endpoints, and issue no save-to-flash operation (upstream notes flash saving exists but is not implemented). No physical HID device was opened and no hardware write was executed during migration
- Verification: exact detector positives/negatives, firmware request/parser golden, Direct four-exchange sequence, Breathing speed/effect packet golden, Rainbow brightness split, Chase random-mode behavior, invalid settings, topology/mode metadata, focused 8/8 tests, rustfmt, strict Clippy, app guard integration, and xtask inventory/source audit
- Deleted native files after focused parity validation: all five files under `Controllers/AMDWraithPrismController`

Physical AMD Wraith Prism hardware evidence remains a release blocker until matching hardware completes live validation.

## DRGBController

- Rust package: `openrustygb-driver-drgb`
- Detector parity: all 33 pinned DeepRGB/Airgoo/NEEDMAX/JPU/YICO VID/PID registrations across vendors `2486`, `2023`, and `1368`; native detector matching is VID/PID-only and the Rust app revalidates that exact model immediately before open
- Preserved device table: native channel counts from 4 through 36, per-channel maxima `60/132/256/512`, and protocol generations 1 through 4 remain model data rather than inferred behavior
- Preserved model: LED-strip device, one Direct per-LED mode (`FFFF`), manually resizable channel topology, native channel naming including Strimer, LCD/LED/ARGB, and A/B/C/D/E banks, with zero LEDs configured by default
- Preserved protocol v4: 1025-byte HID reports, 72-byte channel-count header, first 316 LEDs then 340 LEDs/report, packet indices beginning at 100, RGB payload order, and native packet-count/high-low metadata
- Preserved protocol v3/v1: 65-byte HID reports, `60 BB` / `46 BB` topology packets, 21 RGB LEDs per 63-byte payload, and native final-packet command-offset rules for arrays `64` and `47`; v2 retains per-zone 20-LED packets with packet/count/channel/`BB` prefix
- Pinned narrowing behavior is retained: native stores each configured zone LED count in an `unsigned char` before writing the topology bytes, so a configured count of 256 is advertised as zero even though the frame loop can still process the full zone
- Keepalive contract: native sends a keepalive when more than 500 ms elapsed since the prior commit and polls every 300 ms; Rust exposes the same timing and serializes the intended `65` keepalive with a deterministic zeroed tail instead of copying native uninitialized stack bytes
- Safety boundary: `probe-drgb` performs HID enumeration only; `set-drgb --confirm-reversible-write <VID:PID> <zone-counts> <colors...>` validates model/topology/color cardinality before opening, refuses ambiguous matches, revalidates the endpoint, and exposes no persistent-write path. No HID hardware write was executed during migration
- Verification: all 33 IDs and negative identity behavior, special channel naming, byte-exact v1/v2/v3/v4 representative packets, native 256-count narrowing, deterministic keepalive, invalid topology rejection, focused 8/8 tests, strict Clippy, app guard test, and whole-app `cargo check`
- Deleted native files after focused parity validation: `DRGBController.cpp/.h`, `DRGBControllerDetect.cpp`, `DRGBDevices.cpp/.h`, `RGBController_DRGB.cpp/.h`

Physical DRGB hardware evidence remains a release blocker until a supported controller completes live validation.
## NZXTHue1Controller

- Replaced native NZXT Smart Device V1 / Hue 1 HID family with `openrustygb-driver-nzxt-hue1`.
- Preserves upstream USB identity `1E71:1714`, HID enumeration semantics, 65-byte initialize (`01 5C`) and start-reporting (`01 5D`) lifecycle writes, then blocking 21-byte input reads until one complete status report is returned. Short reads are discarded exactly as upstream; transport errors are surfaced instead of silently looping on a failed read.
- Parses firmware from status bytes `0x0B`/`0x0E`, accessory type from `status[0x10] >> 3`, and device count from `0x11`; Hue+ strips contribute 10 LEDs each, all non-strip accessory types follow upstream's 8-LED path. The single linear `Hue 1 Channel` zone and strip/fan segment sizing remain 10/8 LEDs respectively.
- Preserves all 12 upstream modes and values: Direct `00`, Fading `01`, Rainbow Wave `02`, Marquee `03`, Cover Marquee `04`, Alternating `05`, Pulsing `06`, Breathing `07`, Alert `08`, Candlelight `09`, Wings `0C`, Wave `0D`, with native speed range `0..4` and left-direction option bit `0x10`.
- Preserves the exact two-report RGB transaction: report 1 begins `02 4B`, embeds mode/options/`(color_index << 5) | speed`, carries up to 20 colors as GRB from offset 5; report 2 begins `03` and carries the remaining up to 20 GRB colors. Indexed effects with 1..8 colors repeat each selected color across 40 positions and emit one report pair per index, matching native behavior.
- Rust validates the native 40-LED buffer bound and short HID writes deterministically instead of permitting native stack-buffer overflow/unchecked write completion.
- App exposes enumeration-only `probe-nzxt-hue1` (no open, no reports) and `set-nzxt-hue1 --confirm-reversible-write ...`; the guarded write path revalidates a unique endpoint, performs the native startup/read lifecycle, applies the requested transient effect, then relies on `HidOutput` RAII for handle teardown. No hardware write was executed during migration.
- Focused packet/lifecycle/model tests cover matcher negatives, firmware/accessory parsing, GRB split boundaries, indexed-color replication, zero-color effects, startup short-read retry behavior, and mode/topology metadata. Physical-device evidence remains a release blocker until matching hardware is available.

## JGINYUEInternalUSBController

- Rust package: `openrustygb-driver-jginyue-internal-usb`
- Detector parity: upstream HID VID `0416`, PID `A125`, with interface, usage page, and usage unconstrained; app refuses ambiguous matching endpoints before any open
- Preserved identification lifecycle: guarded runtime use sends the native zero-padded 16-byte firmware query `01 A0`, performs one blocking 16-byte input read, accepts only response signature `01 5A`, and formats bytes 2/3 as `<major>.<minor>`; an invalid response remains the native empty firmware string
- Preserved model: motherboard device, vendor `JGINYUE`, description `JGINYUE USB ARGB Device`, DMI-mainboard-dependent device naming surface, and two manually configurable linear `Addressable RGB Header 1/2` zones with native `0..100` LED bounds
- Preserved modes/order: Off `10`, Static `11`, Breathing `12`, Strobe `13`, Cycling `14`, Random `15`, Wave `17`, Water `19`, Direct `20`; speed and brightness retain byte-wide `0..255` ranges/defaults, and Water retains left/right direction
- Preserved protocol: header configuration report `05 <zone> <led-count> <rg-swap> <direction> <direct-enable>` as a zero-padded 16-byte HID output; hardware-mode report `06 <zone> <mode> <R> <G> <B> <brightness> <speed>` after the native 20 ms inter-report delay; Direct enables the header when entering mode then sends the exact 302-byte feature report `04 <zone> <RGB...>` for up to 100 LEDs
- Safety boundary: `probe-jginyue-internal-usb` is HID-enumeration-only and explicitly does not open the device or issue the firmware query. Header-size, hardware-mode, and Direct commands require `--confirm-reversible-write`, validate all counts/settings before opening, revalidate one unique endpoint immediately before open, and expose no persistent-write path. No hardware write was executed during migration
- Verification: VID/PID matcher positives/negatives, firmware request/parse golden, stripe/mode/direct packet goldens, Direct-enable lifecycle test, invalid bounds, mode/topology metadata, focused driver tests and strict Clippy; physical-device evidence remains a release blocker
- Deleted native files: `JGINYUEInternalUSBController.cpp/.h`, `JGINYUEInternalUSBControllerDetect.cpp`, and `RGBController_JGINYUEInternalUSB.cpp/.h`

## JGINYUEInternalUSBV2Controller

- Rust package: `openrustygb-driver-jginyue-internal-usb-v2`
- Detector parity: USB `1A86:E30B` plus the native case-insensitive system-manufacturer substring check for `JGINYUE`; Windows retains VID/PID-only HID matching while non-Windows retains interface `0`, usage page `FF00`, usage `0001`. The companion CDC endpoint uses the same USB VID/PID at `115200` baud
- Preserved initialization: exact 64-byte `01 0F` MCU-status request, 20 ms pacing, 1000 ms timed input read, zone bitmask at byte 4, per-bit maximum LED counts at bytes 5..12, followed by one exact `01 11 <AREA>` request/read pair for every discovered area. Invalid or timed-out status yields the native zero-zone model; failed per-zone reads retain the discovered area/max with deterministic zero settings instead of native uninitialized memory
- Preserved zone model: dynamic strip/fan areas `01/02/04/08/10/20/40` map to `ARGB Strip Header 1/2` and `ARGB Fan Header 1..5`, are linear/manual-size zones, and retain the MCU-reported per-zone maximum with the upstream 100-LED addressable ceiling. Global-zone support remains false as in the pinned implementation
- Preserved hardware effects/order: Direct `20`, Off `10`, Static `11`, Breathing `12`, Cycling `14`, Random `15`, Wave `17`, Water `19`, Rainbow `1A`, Multicolor CYCLING `1C`, Sunrise `1D`, Rotate Star `1E`, Meteor `1F`, Cycling Breathing `21`, Raining `22`, Multicolor Water 1 `24`, and Multicolor Water 2 `23`. Spring `16`, Multicolor Wave `1B`, Sync `0F`, and Hourglass `25` remain unexposed exactly like upstream
- Preserved HID mode packet: zeroed 64-byte `01 01 <AREA> <MODE> <LED_COUNT> <COLOR_COUNT|DIRECTION<<4> <SPEED> <BRIGHTNESS> <RGB...>` with at most eight mode colors and native 10 ms post-write pacing. Static keeps brightness, Wave/Water keep mode-specific color, and multicolor modes retain their 1..8 color contract
- Preserved Direct CDC protocol: `10 01 <AREA> 20 <LED_COUNT> 00 00 00 <RGB...>` with nominal length `10 + 3*N`; when that length is exactly divisible by 64, two zero bytes are appended exactly as upstream. Direct remains unavailable without the optional CDC interface
- Firmware parity: the pinned V2 controller's `GetDeviceFWVersion()` returns an empty string and performs no firmware query; Rust preserves that surface rather than inventing a firmware transaction
- Safety boundary: `probe-jginyue-internal-usb-v2` performs only DMI, HID metadata, and USB-serial enumeration; it opens neither interface and sends no protocol request. HID mode writes and CDC Direct writes require `--confirm-reversible-write`; commands refuse ambiguous HID endpoints, require an explicit CDC port for Direct, rediscover topology only after confirmation, and validate requested LED counts against the discovered per-area maximum before lighting output. No hardware write was executed during migration
- Verification: platform/DMI detector tests, MCU status/zone discovery lifecycle goldens, timeout/invalid-response behavior, exact HID effect packet/color-limit tests, exact CDC RGB and 64-byte-boundary padding golden, dynamic zone/model/mode-order tests, focused driver tests and strict Clippy, and app compilation
- Deleted native files: `JGINYUEInternalUSBV2Controller.cpp/.h`, `JGINYUEInternalUSBV2ControllerDetect.cpp`, and `RGBController_JGINYUEInternalUSBV2.cpp/.h`

## ASRockPolychromeUSBController

- Rust package: `openrustygb-driver-asrock-polychrome-usb`
- Detector parity: both native VID/PID-only endpoints are preserved, ASRock motherboard `26CE:01A2` and DeskMini addressable strip `26CE:01A6`, with detector identity retained per model
- Preserved discovery: exact header-table request sequence for LED counts (`14/02`), RG-swap mask (`14/03`), and availability (`14/01`), followed by one `11 <zone>` query for every available slot. The third native request uniquely uses a 64-byte output while the others use 65 bytes; Rust preserves that exact length with the generic safe HID writer
- Preserved zones: raw slots `0..7` remain RGB LED 1/2, Addressable Header 1/2, PCH, IO Cover, PCB, and Addressable Header 3/Audio. Slots are present only when the count is not `1E` and the availability bit is set; addressable slots 2/3/7 remain manually configurable `0..100`, while onboard/fixed zones retain their table count
- Preserved RG-order behavior: effective per-zone RG-swap is the hardware bit OR a settings-forced bit; native per-zone writes/direct RGB retain RGB when swapped and GRB otherwise. Guarded Direct first disables the hardware RG-swap mask exactly like `DeviceUpdateMode`, while hardware modes restore the effective mask
- Preserved modes/order and native frontend quirk: Off `00`, Static `01`, Breathing `02`, Strobe `03`, Spectrum Cycle `04`, Random `05`, a second duplicate Random `05` (the pinned source accidentally mutates/pushes `Random` instead of `Music`), Wave `07`, Spring `08`, Stack `09`, Cram `0A`, Scan `0B`, Neon `0C`, Water `0D`, Rainbow `0E`, Direct `0F`; reversed speed metadata remains `FF` slowest, `E0` default, `00` fastest
- Preserved packets: zone effects use 65-byte `00 10 00 <ZONE> <MODE> <RG/GR> <B> <SPEED> FF ... <all-zone@16>` followed by one 64-byte acknowledgement; size/RG-swap writes use header command `15`; the otherwise-unused private commit `12` packet is serialized/tested but not invented into normal write flows
- Preserved Direct behavior: current per-zone colors are concatenated with the native RGB/GRB rule and zero-padded to `(sum(zone leds_max) + 8) * 3`; initial chunk is `10 FF E3` with payload offset 9/capacity 54 and byte 64=`65`, subsequent chunks are `10 FF E4` with payload offset 5/capacity 57 and byte 64=`65`, each followed by the native 64-byte acknowledgement
- Safety boundary: `probe-asrock-polychrome-usb` is HID-enumeration-only and never opens a device or reads/writes configuration. Because upstream documents automatic saving on each update, hardware modes, Direct, and configurable zone-size writes require `--confirm-persistent-write`; explicit model selection and unique endpoint revalidation occur before opening. No ASRock hardware write was executed during migration
- Verification: dual-model matcher tests, exact mixed 64/65-byte discovery lifecycle, topology/RG-swap parsing, zone packet golden, Direct chunk/padding goldens, config/commit packet tests, duplicate-Random/model metadata tests, six focused tests and strict driver Clippy. App integration was added; a concurrent unfinished Nollie family temporarily blocks app-wide compilation independently of this crate
- Deleted native files: `ASRockPolychromeUSBController.cpp/.h`, `ASRockPolychromeUSBControllerDetect.cpp`, and `RGBController_ASRockPolychromeUSB.cpp/.h`

## WitmodKeyboardController

- Rust package: `openrustygb-driver-witmod-keyboard`
- Devices: Witmod GK8110 TKL and GK8120 full-size keyboards, including rebadged platform variants sharing the same USB identity
- Detector parity: HID VID `0416`, PID `C345`, interface `2`; usage page and usage remain unconstrained exactly like the native interface-only registration
- Preserved identification lifecycle: guarded runtime use sends the native 64-byte `01 0D` device-info request, retries up to 10 reads at 150 ms each, skips unrelated effect reports, extracts the final `V...` firmware field, distinguishes `GK8110` from `GK8120`, and defaults to the TKL layout when the request is unanswered or the model is unrecognised
- Preserved layouts: ANSI QWERTY TKL exposes 87 keys in a 6x17 matrix; full-size exposes 104 keys in a 6x21 matrix. Native hardware color offsets remain aligned after ANSI removal of the ISO-only pound and ISO-backslash positions
- Preserved modes/order: Static `00`, Direct `0A`, Wave `02`, Breathing `03`, Radar `04`, Star Interactive `06`, Line Interactive `07`, Ripple Interactive `08`, Stars `09`, Cross Interactive `0B`, Horizontal Bars Interactive `0C`, Ripple Random `0E`, Running Line `0F`, and Fireworks Interactive `10`; brightness and effect speed remain `0..4` with native midpoint speed `2`
- Preserved mode wire format: 64-byte output report beginning `01 07`, mode at byte 6, brightness at 7, speed at 8, foreground RGB at 9..11, optional background RGB at 12..14, direction at 15, and random-color flag at 16. Radar/Running Line keep the native anticlockwise/clockwise values `07/06`; other directions keep `00..05`
- Preserved Direct transfer: eight 64-byte `01 0F` output reports, packet index at byte 4, native payload-size byte `36` except final `12`, native 512-byte staging-buffer offsets, and one 10 ms delay after the complete transfer
- Safety boundary: `probe-witmod-keyboard` performs HID metadata enumeration only and deliberately does not send the model-info request; Direct/effect commands require `--confirm-reversible-write`, validate settings before opening hardware, refuse ambiguous endpoint matches, and query model identity only after the explicit write guard. No hardware write was executed during migration
- Verification: interface-only detector positives/negative, device-info filtering/retry/fallback, exact mode/report goldens, exact Direct packet headers/offsets/final packet size, GK8110/GK8120 count validation, mode/topology metadata, focused rustfmt/strict Clippy/7 driver tests, and app-wide compilation
- Deleted native files: `WitmodKeyboardController.cpp`, `WitmodKeyboardController.h`, `WitmodKeyboardControllerDetect.cpp`, `RGBController_WitmodKeyboard.cpp`, `RGBController_WitmodKeyboard.h`

No Witmod device-info request or lighting write was executed during this contraction. Physical-device evidence remains a release gate.

## ZETKeyboardController

- Rust package: `openrustygb-driver-zet-keyboard`
- Device: ZET Blade Optical keyboard, HID `2EA8:2125`, interface `1`, usage page `FF00`; native detector leaves usage unconstrained
- Preserved layout: one 104-key `Keyboard` matrix zone, 6 rows by 22 columns, including the native sparse matrix map and the exact 22 skipped hardware color indices
- Preserved modes/order: Custom `1C`, Static `02`, Breathing `03`, Reactive `04`, Reactive Raindrop `05`, Reactive Ripple `06`, Reactive Laser `07`, Waves `08`, Rain `09`, Spectrum Cycle `0A`, Rainbow Wave `0B`, Rainbow Wave Center `0D`, Rainbow Wave Cross `0F`, Vortex `0C`, Traffic `0E`, Gradient `15`, and Off `01`; brightness and speed remain `0..4` with defaults `4` and `2`
- Preserved palette behavior: threshold each RGB channel at `>127`, form the native three-bit mask, then swap palette indices `3`/`4` for blue/yellow; Static black forces brightness to zero and non-black Static colors subtract one from the palette index
- Preserved Custom output: 65-byte HID output reports beginning `04 AE 01`, mode `1C`, speed `02`, brightness at byte 7, separator `FF` at byte 8; colors are emitted as `<hardware-key-id,R,G,B>` tuples with hardware IDs offset by `80`, exactly skipping indices `1,17,18,19,20,75,77,78,79,83,85,96,98,100,108,109,111,112,113,116,123,125`; native 12 ms inter-report pacing is retained
- Preserved effect output: one zero-filled 65-byte HID output report with mode at byte 5, speed at 6, brightness at 7, palette/random selector at 8; native 12 ms controller delay plus the RGB wrapper's additional 15 ms settle delay are retained
- Safety boundary: upstream marks every exposed mode, including Custom, automatic-save, so app lighting commands require `--confirm-persistent-write`; `probe-zet-keyboard` performs HID metadata enumeration only, opens no device, and writes no report; ambiguous matching endpoints are refused
- Verification: detector wildcard-usage positives/negative interface and page cases, palette threshold/swap golden, Static black behavior, random effect encoding, exact Custom packet header/key-index skips/terminator, exact-write dispatch, invalid settings, full 17-mode metadata and matrix shape, focused rustfmt/tests/strict Clippy, app probe/guard integration, xtask ledger, and native deletion after parity tests
- Deleted native files: `ZETKeyboardControllerDetect.cpp`, `ZETBladeOpticalController.cpp`, `ZETBladeOpticalController.h`, `RGBController_ZETBladeOptical.cpp`, `RGBController_ZETBladeOptical.h`

No ZET HID device was opened and no lighting report was written during this migration. Physical-device evidence remains a release gate.

## MSIKeyboardController

- Rust package: `openrustygb-driver-msi-keyboard`
- Preserved all four HID registrations: MSI VID `1462`, Mystic Light PIDs `1562`/`1563`/`1564` and MS-1565 PID `1601`, with native wildcard interface plus usage page `00FF`, usage `0001` matching.
- Mystic Light 64-byte protocol preserves report `02 00`, mode/speed/brightness/color-count fields and up to seven RGB colors; all seven native modes, single `MSI Zone`/`MSI LED`, brightness `1..10`, and transition speed `0..2` are retained.
- MS-1565 preserves the native two-report transaction: zone selector `02 01 <1|2|4|8|15>` followed by `02 02`, exact mode byte, little-endian cycle duration `1200 - 9*speed`, fixed bytes `0F 01`, wave direction, and up to nine timed RGB keyframes with brightness scaling plus the native 100% wraparound keyframe.
- MS-1565 mode topology preserves all 25 upstream entries: Off, Static, Breathing, Color Cycle, and Wave, each at device scope plus zones 1..4; speed remains `0..100`, brightness `0..100`, and wave direction remains right-to-left/left-to-right.
- App exposes enumeration-only `probe-msi-keyboard`; guarded `set-msi-keyboard-64` and `set-msi-keyboard-1565` require `--confirm-persistent-write`, re-enumerate and reject ambiguous endpoints before opening, and were not executed during validation.
- Verification covers all detector IDs/wildcards, exact Mystic and MS-1565 packet bytes, zone masks, speed/keyframe math, range rejection, and complete mode/topology metadata. Physical-device evidence remains a release gate.

## MintakaKeyboardController

- Rust package: `openrustygb-driver-mintaka-keyboard`
- Device: VSG Mintaka keyboard, exact HID `05AC:0256`, interface `0`, usage page `0001`, usage `0006`
- Preserved model: ISO 60% Keyboard layout with 62 logical LEDs and upstream LED sequence positions, including sparse hardware indices through `109`
- Preserved modes: Custom plus Static, Keystroke Light Up/Dim, Sparkle, Rain, Random Colors, Breathing, Spectrum Cycle, Ring/Vertical/Horizontal gradients, Around Edges, keystroke line/ripple effects, Sequence, Wave/Tilted Lines, Back and Forth, and Off; speed/brightness remain `0..15`
- Preserved protocol: 65-byte HID feature reports with report ID `00`; customization on/off command, LED special-effect page start (`04 13`, 18 pages), five four-effect definition reports, three blank reports, nine 64-byte custom-color pages using `80 RR GG BB`, selected-effect page, communication end, and effect start. Native 10 ms pacing and feature-report reads after customization, page-start, and communication-end are retained
- Safety boundary: upstream marks every exposed mode automatic-save, so app writes require `--confirm-persistent-write`; `probe-mintaka-keyboard` enumerates metadata only and never opens a HID device. No hardware write was executed during migration
- Verification: exact detector matcher/negative interface, pinned 62-key sequence sentinels, transaction command/count golden, effect-page check codes, custom-color position mapping, model metadata, app persistent-guard test, focused driver tests and strict Clippy
- Native source note: this checkout contained an empty `Controllers/MintakaKeyboardController` directory; parity was reconstructed against pinned upstream commit `8121ee29f46d58f90a56348eb5bf7a64f52f923b` before removing the empty native directory

## MNTKeyboardController

- Rust package: `openrustygb-driver-mnt-keyboard`.
- Preserves both pinned HID registrations: MNT Reform Keyboard `1209:6D02` and MNT Pocket Reform Keyboard `1209:6D06`, interface 0, usage page `0x0001`, usage `0x0006`.
- Preserves the six-row layouts (14 columns / 84 RGB slots and 12 columns / 72 RGB slots), native sparse matrix holes, single Direct per-LED mode, and exact six-report `xXRGB + row + BGR` output protocol (48-byte Reform reports, 42-byte Pocket reports).
- `probe-mnt-keyboard` is enumeration-only. `set-mnt-keyboard --confirm-reversible-write <reform|pocket> ...` refuses ambiguous endpoints and performs no persistent save.
- Focused driver tests and strict Clippy pass; native family is deleted only after these parity checks. No hardware writes were executed during migration.

## OKSController

- Rust package: `openrustygb-driver-oks-keyboard`.
- Preserved detector: OKS VID `1C4F`, optical RGB PID `EE88`, HID interface `1`; the app probe filters the exact interface and uses enumeration metadata only without opening the device.
- Preserved constructor/init: opening the native controller immediately emits WRGB Direct settings with brightness `0`, speed `2`, direction `1`, report ID `04`, then waits 2 ms. Guarded app writes reproduce this initialization only after `--confirm-reversible-write` is present.
- Preserved modes: Direct plus User mode1..5, brightness `0..5`, speed `0..6`, left/right direction encoding `0/1`, exact `5C` packet header, WRGB command `15`, little-endian 32-bit brightness field, `FF FF` trailer, and native checksum rule (`35 + head + length + command + last data byte`, wrapping to `u8`).
- Preserved topology: serials beginning with `B` select the 6x17 / 102-slot TKL layout; all other serials select the 6x21 / 126-slot optical layout, with the native sparse matrix maps retained in the Rust driver.
- Preserved Direct protocol: every logical frame is expanded onto the physical 6x21 stride and serialized as nine WLED (`17`) HID reports, 14 positions per report, each `position,R,G,B`, report ID `04`, followed by the native 5 ms frame delay. TKL rows retain the native 21-column physical stride between logical rows.
- Safety correction: every HID report is checked for an exact 65-byte write; mode values and topology-specific color counts are validated before I/O. `set-oks-direct` and `set-oks-mode` require `--confirm-reversible-write`; no hardware write was executed during migration.
- Verification: detector negative-interface test, byte-exact initialization and mode packets, WLED frame goldens, TKL stride/topology tests, validation/short-write tests, focused rustfmt, 8/8 driver tests, strict driver Clippy, app enumeration/guard wiring, xtask family/detector ledger.
- Deleted native files: `OKSKeyboardController.cpp`, `OKSKeyboardController.h`, `OKSKeyboardControllerDetect.cpp`, `RGBController_OKSKeyboard.cpp`, `RGBController_OKSKeyboard.h`.

Physical OKS hardware was not present for this contraction, so no HID device was opened and no hardware write was performed.

## NollieController

The December update adds six USB serial registrations with vendor `3A59`. The offline CDC planner validates channel lengths, maps board order to wire order and builds GRB blocks or compact stream packets. Serial handshaking and live output remain open.

- Rust package: `openrustygb-driver-nollie`.
- Preserved all 16 pinned HID registrations: legacy `3061:4714/4716`, full-speed `16D2:1F01/1F11/1616/1617/1618`, OS2 `16D5:4714/4716/1F01/1F11`, and OS2_1 composite `16D5:2A32/2A16` on interface 0 plus `2A08/2C08/2A01` on interface 2.
- Preserved model topology: 32/16/8/1 channel variants, per-channel maxima `256`, `126`, `630`, `42`, or `525` as native; the legacy/OS2 physical channel remap tables (`ch32`, `ch16`, `n16`) are retained, as are native `Channel`, `Channel ATX`, `Channel GPU`, and `Channel EXT` names.
- Preserved high-speed protocol for 16/32-channel families: exact 1025-byte HID reports, physical channel byte, big-endian 16-bit LED count, GRB payload, flag byte `1` on physical channel 15 and `2` on channel 31, mandatory empty flag-channel reports, sorted physical-channel send order, and 8 ms pacing after the two flag reports.
- Preserved full-speed protocol for the remaining families: exact 65-byte reports, 21 RGB pixels per packet, model-specific packet intervals (`2`, `6`, `25`, `30`), RGB vs GRB byte order, and the final `FF` update report after whole-controller output.
- Preserved configuration behavior: legacy Nollie1 LED-count packet `FE 03` with little-endian counts; legacy Nollie32 zone-26 MOS packet `80 <bool>` with the native `>20 LEDs => MOS off` threshold. Other zone-size changes intentionally send no hardware packet because native does not.
- Safety correction: invalid model/protocol combinations, zone counts, per-zone LED limits, ambiguous endpoints, and short HID writes are rejected deterministically. `probe-nollie` is enumeration-only; `set-nollie-zone` and `set-nollie-zone-size` require `--confirm-reversible-write` before any device open.
- Verification: all-variant detector/interface tests, model/map sentinels, high-speed sorted/flag/GRB golden, full-speed packetization/interval/color-order/update goldens, exact legacy configuration packets, metadata, protocol/shape rejection, exact-write test, focused rustfmt, 9/9 driver tests, strict Clippy, full app check, and app guard test.
- Deleted native files: `NollieController.cpp`, `NollieController.h`, `NollieControllerDetect.cpp`, `NollieDevices.cpp`, `NollieDevices.h`, `RGBController_Nollie.cpp`, `RGBController_Nollie.h`.

Physical Nollie hardware was not present for this contraction; no HID device was opened and no hardware write was performed.

## FnaticStreakController

- Devices: Fnatic Streak (`2F0E:0101`), miniStreak (`2F0E:0102`), and Streak65 (`2F0E:0105`), HID interface 1.
- Topology: full/Streak65 expose the native 124-slot 6x22 matrix; miniStreak exposes the native 106-slot 6x18 matrix, including sparse/unused hardware indices.
- Modes: Direct plus Pulse, Wave, Reactive, Reactive Ripple, Rain, Spectrum Cycle/Fade, and Rainbow Gradient; brightness/speed ranges remain 0..100 and native direction/color semantics are preserved.
- Protocol: legacy Direct and all hardware effects use 65-byte HID output framing with 24-bit total length/offset and 57-byte chunks. Streak65 Direct preserves the pinned special 64-byte `0F 15 ... 0F 03` packet and its first-color-only behavior. Direct keepalive timing remains 500 ms idle / 100 ms poll.
- Safety: `probe-fnatic-streak` is enumeration-only. Direct frames require `--confirm-reversible-write`; hardware effects require `--confirm-persistent-write` because native command `0x05` automatically sends save `0x13` and profile refresh `0x04`.
- Validation: focused driver tests, strict Clippy, and rustfmt are required before native removal. No HID writes are executed during validation.

## AMDWraithPrismController

- Device: AMD Wraith Prism (`2516:0051`), HID interface 1, usage page `FF00`.
- Topology: 17 logical LEDs: logo `00`, fan `01`, plus 15 ring LEDs in native order `08,07,06,05,04,03,02,10,0F,0E,0D,0C,0B,0A,09`.
- Modes: Direct, Breathing, Spectrum Cycle, Rainbow Wave, Bounce, Chase, and Swirl; exact 0..4 speed translation tables, ring mode bytes, brightness rules, direction/random flags, and three mode-specific logo/fan/ring colors are preserved.
- Protocol: exact 65-byte HID output reports paired with one blocking 64-byte input read per upstream command. Direct preserves enable/apply followed by 2-LED logo/fan and 15-LED ring packets. Hardware effects preserve enable, logo/fan updates, ring channel remap/update, and final apply ordering.
- Safety: `probe-amd-wraith-prism` is enumeration-only; it deliberately does not run the native firmware query because that query writes HID state. Lighting commands require `--confirm-reversible-write`; upstream notes device flash-save exists but does not implement it, so no persistent command is exposed.
- Validation: focused driver tests, strict Clippy, and rustfmt pass before native deletion. No HID open/write/read is executed during validation.
- Deleted native files: `AMDWraithPrismController.cpp`, `AMDWraithPrismController.h`, `AMDWraithPrismControllerDetect.cpp`, `RGBController_AMDWraithPrism.cpp`, `RGBController_AMDWraithPrism.h`.

## CorsairHydroPlatinumController

- Devices: all 13 pinned Corsair Hydro Platinum/Pro XT/Elite registrations (`1B1C:0C17/0C18/0C19/0C20/0C21/0C22/0C29/0C2D/0C35/0C36/0C37/0C40/0C41`), preserving native wildcard HID interface/usage matching and model names.
- Topology: fixed 16-LED 5x5 CPU-block matrix. Platinum/Pro XT models additionally allow the native manually-sized 0..32-LED fan header; Elite variants remain pump-only.
- Mode: Direct only. RGB is serialized in native BGR order.
- Protocol: 65-byte HID packets, native rolling 1..31 sequence field, CRC-8/0x07 PEC over bytes 2..63, three constructor magic write/read exchanges, then 20/20/8 LED color chunks using command classes 4/5/6. Every packet preserves the native 5 ms pacing requirement.
- Safety: `probe-corsair-hydro-platinum` is enumeration-only and never runs constructor magic/firmware exchanges. Direct writes require `--confirm-reversible-write`; upstream exposes no save/effect path. Validation executes no HID I/O.
- Validation: focused driver tests, strict Clippy, and rustfmt pass before native removal.
- Deleted native files: `CorsairHydroPlatinumController.cpp`, `CorsairHydroPlatinumController.h`, `CorsairHydroPlatinumControllerDetect.cpp`, `RGBController_CorsairHydroPlatinum.cpp`, `RGBController_CorsairHydroPlatinum.h`.

## RealtekBridgeController

- Devices: Realtek USB-to-SSD bridges `0BDA:9220`, `0BDA:9201`, and `0BDA:9210`, usage page `FF00`, usage `0001`.
- Behavior: 11 modes, 1..=20 LEDs, brightness `0..=255`, effect speed `1..=100`, and the native 3220-byte effect table. Direct sends per-LED RGB after the header brightness write. Effects rebuild the native table and then clear application control.
- Safety: `probe-realtek-bridge` is enumeration only. Direct and effect commands require `--confirm-reversible-write` and refuse more than one matching endpoint. No device was opened during validation.
- Verification: 6/6 driver tests, strict Clippy, and the app guard test.
- Deleted native files: `RealtekBridgeController.cpp`, `RealtekBridgeController.h`, `RealtekBridgeControllerDetect.cpp`, `RGBController_RealtekBridge.cpp`, `RGBController_RealtekBridge.h`.

## AsusAuraCoreController

- Devices: ASUS VID `0B05`. Core `REGISTER_HID_DETECTOR` PIDs `1854/1866/1869` (VID/PID only). Laptop SCAR 15 `19B6` and SCAR 17 `1866` usage `FF31:79`. Laptop is matched before Core so `1866` plus that usage is the laptop.
- Behavior: Direct is HID feature reports, 64 bytes. GA15DH Direct is 20 colors in two reports. Laptop Direct is 167..=185 colors in 12 reports. Keyboard Core has no Direct path; Core CLI Direct is the GA15DH frame.
- Safety: `probe-asus-aura-core` enumerates only. `set-asus-aura-core` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 13/13 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `AsusAuraCoreController` tree including both detectors.

## CorsairPeripheralController

- The 38 December registrations use vendor `1B1C`. 36 require interface and page, and two require only a page. A separate legacy K65 Mini path uses interface 1 with 1,025-byte reports and excludes the V2 page `FF42`. Keyboard layout follows the firmware PID switch.
- Behavior: Direct is HID output. Keyboards stream 168-byte R/G/B planes (`0x7F` then submit `0x07`/`0x28`); K55 RGB is three-zone `0x25`; mice are zone-index RGB `0x22`; mats/ST100 are RGB triples with ST100 logo remap `{0,1,2,3,5,6,7,8,4}`. K55 PRO XT scatters 111 keys into a 137-slot colour bank; the native 419-byte copy is padded with zeros past 411. Software-control init is included in apply.
- Safety: `probe-corsair-peripheral` enumerates only. `set-corsair-peripheral` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 11/11 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CorsairPeripheralController` tree including detector.

## HyperXKeyboardController

- Devices: HyperX VID `0951` and HP `03F0`. 13 detectors: Origins/Core/60/65/2 65, Elite, Elite 2, FPS, Eve 1800. Linux vs Windows interface and usage splits follow native `#ifdef _WIN32`.
- Behavior: Direct keeps native transport: Origins/Elite 2 feature 65, Elite/FPS feature 264, Core/Origins 2 65/Eve output 65. LED counts are 107/89/71/77/74/128/128/106/10.
- Safety: `probe-hyperx-keyboard` enumerates only. `set-hyperx-keyboard` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 13/13 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `HyperXKeyboardController` tree including eight detectors.

## LenovoControllers

- Rust package: `openrustygb-driver-lenovo-usb`
- Devices: 23 detectors. ITE `048D` Legion USB and Gen7/8 use usage page `FF89` usage `07`. 4-zone Ideapad and Legion 5 use the same page with usage `CC`. PID `C963` is registered twice; the Ideapad 3-15ach6 detector wins. M300 is Lenovo `17EF:60E4` usage `FF01:01`. K510 is `17EF:619A` interface 1 usage `FF1C:0092`.
- Behavior: Legion USB, Gen7/8, and 4-zone Direct are HID feature reports (192, 960, and 33 bytes). M300 and K510 are HID output reports. Gen10 packets store payload length in bytes 2 and 3. Legion 5 Gen 10 does not expose Direct.
- Safety: `probe-lenovo-usb` enumerates only. `set-lenovo-usb` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 14/14 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `LenovoControllers` tree including four detectors.

## CoolerMasterController

- Rust package: `openrustygb-driver-cooler-master`
- Devices: Cooler Master VID `2516`. 36 `REGISTER_HID` rows: V1/V2 keyboards, ARGB, Gen2 A1, RGB, small ARGB, MM530/MM711/MM712/MM720/MM730, MP750 mats, Radeon 6000/6900, GM27-FQS, and GD160. Commented MM531 does not match. GPU rows match interface only. Mats match usage only.
- Behavior: Direct is 65-byte HID output (`hid_write`). Keyboard V1 is 128 LEDs. Keyboard V2 is 255 LEDs with a PID-specific preamble. ARGB, small ARGB, and Gen2 lengths are per port or channel.
- Safety: `probe-cooler-master` enumerates only. `set-cooler-master` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 7/7 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CoolerMasterController` tree including detector.

## LogitechController

- Rust package: `openrustygb-driver-logitech`
- Devices: one detector file with 63 compiled `HID` rows. Four rows have no vendor and no product: usage page `FF00` usage 2, page `FF43`, interface 1 page `FF00`, and page `FFA0` usage 1. Those are generic `HID++` rows. Every other row is specific. A specific vendor and product hit skips the generic rows for that endpoint, even when the specific row's interface does not match. G213 `C336` therefore matches the G213 row and not the generic page `FF43` row. A G213 endpoint on the wrong interface matches nothing. Product `C547` matches both the G915 receiver 2 row and the specific `HID++` row. X56 uses vendor `0738` and has separate usage 1 and usage 3 rows. G Pro mice use Lightsync function id `3C`. G203, G303, and G403 HERO use `3A`.
- Behavior: G213 direct color is a 20-byte report ending in `02`. G810 and G Pro direct frames are 64 bytes with page `0C` and command `3D`. G910 uses page `0F` and command `3F`. A frame of 15 groups would pass the report and is rejected. Mode speed is multiplied by 100 and stored in 16 bits. G815 and G915 little frames use command `1F`. A G915 frame shorter than 4 bytes sends nothing. A longer frame is clamped to 16 bytes. Wired G915 uses device index `FF` and feature `0A`. Wireless G915 uses device index `01` and feature `0B`. G203 Lightsync reads three colors and then sends apply command `70`. Brightness is multiplied by 5, and a zero result becomes 1. Wave direction 0 writes `06`. Any other direction writes `01`. G600 stores only the low speed byte in an 8-byte feature report. G933 direct mode zero-fills the buffer the native code left uninitialized. Direct mode `01` stores `02` at byte 9. X56 color is two 64-byte feature reports. X56 save is persistent. Lightsync cycle is mode `02` and breathing is mode `03`, the opposite of the Orion keyboards. `HID++` static color stores `02` after a non-black color. Feature index 0 sends no zone report. Plain wave stores brightness 0 as 1 and splits the period bytes.
- Safety: `probe-logitech` enumerates `HID` and prints the rows `RunHIDDetector` would call. It does not open a device. Lighting commands require `--confirm-reversible-write` and exactly one matching endpoint. `save-logitech-x56` and `save-logitech-hidpp` require `--confirm-persistent-write`. Each command builds its report, then refuses to open `HID`. No `HID` device was opened during validation.
- Verification: 7/7 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `LogitechController` tree, including the detector.

## RazerController

- Rust package: `openrustygb-driver-razer`
- Vendor `1532` has 207 HID registrations. 200 check interface, page and usage. Two check interface alone. Five check page and usage without an interface, including both Naga Pro V3 variants. Shared product IDs such as `0F21` require exact collection matching. Packet tests cover the seven added geometries and transaction IDs.
- Behavior: Standard reports are 91 bytes. The checksum XORs bytes 3 through 88 and is stored at byte 89, so the report id, status, and transaction id are outside the checksum. Leviathan V2 `0532` and V2 X `054A` use report index `07`. Other products use 0. Direct mode sends one row at a time and then the custom-mode report. Addressable matrix type `4` uses a 321-byte feature report, report id `04` for rows 0 through 4 and `84` after that, and it does not append the custom-mode report. A zero zone size stores the zone number. Any other size stores `19`. Linear frames keep data size `32`. Extended off uses decimal size 6. Extended wave stores the direction and then the literal `28`. Custom Tartarus, DeathAdder Chroma, Naga Epic, and Mamba 2012 use per-`LED` reports. Orbweaver shifts the matrix by one and leaves a three-byte gap, stored as zero, on row 3. Matrix type none checks the color count and sends no direct report. Classic Kraken and Classic Alt send only the effect byte `01` at `1008`. The other classic Krakens also send `RGB` at their breathing address. Kraken V3 direct is a 15-byte output report `40 03`. Kraken V4 direct is a 64-byte output report and the send path leaves the checksum at zero. Wireless V4 sets byte 9 to `80`. Hanbo zone 0 uses command `32`. Any other zone uses `40`. Colors are green, red, blue. The zone index is appended as decimal text and parsed as hex pairs, and an odd trailing nibble is dropped. Lighting storage is `NO_SAVE`.
- Safety: `probe-razer` enumerates `HID` and matches vendor, product, and interface, usage page, and usage only when the row has them. It does not open a device and does not read DMI. `set-razer-direct`, `set-razer-static`, `set-razer-kraken`, `set-razer-kraken-v3`, `set-razer-kraken-v4`, and `set-razer-hanbo` require `--confirm-reversible-write` and exactly one matching `HID` endpoint. Each command builds its report, then refuses to open `HID`. No `HID` device was opened during validation.
- Verification: 10/10 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `RazerController` tree, including the detector.

## AsusAuraUSBController

- Rust package: `openrustygb-driver-asus-aura-usb`
- The 103 registrations under vendor `0B05` include 74 interface/page rows, 14 page/usage rows, ten product-only rows, three interface-only rows and two full interface/page/usage rows. Omni Receiver and Strix LC III have [dedicated lighting routes](hardware-catalog.md#dedicated-lighting-controls). Spatha X and its dock share an endpoint.
- Behavior: Addressable direct mode sends 65-byte reports `EC 40`. The LED count argument is one byte, so 256 colors become a count of 0. Each report holds 20 colors. The last report sets bit 7 of the device byte. Addressable effects use command `3B`. Motherboard effects use command `35`. Mode `FF` returns after that effect and does not send the color report. Other modes send command `36` with the mask `((1 << count) - 1) << start` in big-endian form. A count of 31 or more, or a copy past the report, is rejected first. The commit byte is `55`. Keyboard frames are 15 per report. A short report fills the unused frame slots with `FF`. The apply step is a `HID` read, so it is not a write. TUF packets store the LED index, except K1 `1945` and K5 `1899`, which store zero. Aura mouse mode is command `51 28`. Product `18CD` places the color three bytes later and leaves a second color at zero. Mouse save is `50 03`. Mouse direct mode sends five colors per report `51 29`. Strix LC direct mode is `EC 40 00 FF` plus red, green, blue and the timing bytes `77 10 F3`. Twenty colors would pass the end of the report and are rejected. Ryuo direct mode uses `EC 40 80`. Its mode report puts program id `22` before the mode. Monitor LEDs are 8-byte feature reports in red, blue, green order. `XG279Q` starts at address 0. The other monitors start at 16. PG32UQ and XG32VC send begin reports `20` and `30` before the LEDs. Balteus direct mode reads 15 colors. Fewer than 15 is rejected. Throne direct mode needs 18 colors and writes 65 bytes from a 365-byte native buffer. Ally direct mode is feature report `5A D1`. More than 20 colors is rejected. The Ally mode command skips byte 9 before the second color and then sends `5A B5`. Spatha direct mode is a 33-byte feature report `10 00 F0` and always reads three colors.
- Safety: `probe-aura-usb` enumerates `HID` and matches vendor, product, and interface, usage page, and usage only when the row has them. It does not open a device and does not read DMI. `set-aura-direct`, `set-aura-mainboard`, `set-aura-keyboard`, `set-aura-tuf`, `set-aura-mouse`, `set-aura-strix`, `set-aura-monitor`, `set-aura-mousemat`, `set-aura-headset`, `set-aura-ally`, and `set-aura-spatha` require `--confirm-reversible-write` and exactly one `HID` endpoint of that kind. `save-aura-mouse` requires `--confirm-persistent-write`. Each command builds its report, then refuses to open `HID`. No `HID` device was opened during validation.
- Verification: 6/6 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `AsusAuraUSBController` tree, including the detector.

## LianLiController

- Rust package: `openrustygb-driver-lian-li`
- Devices: one detector file. The file-scope table has 11 rows. Two are libusb detectors: Uni Hub `0CF2:7750` and the universal screen `0416:8050`. Seven `REGISTER_HID_DETECTOR_IPU` rows use interface 1, usage page `FF72`, and usage `A1`: SL `A100`, AL `A101`, SL V2 `A103`, AL V2 `A104`, SL V2 v0.5 `A105`, SL Infinity `A102`, and Strimer L Connect `A200`. Two `REGISTER_HID_DETECTOR_I` rows ignore usage: GA II Trinity `0416:7373` and GA II Trinity Performance `0416:7371`, both interface 2. The AL10 libusb scan of `0CF2:A101` is not in that table. It is a function-local static constructed the first time an AL `HID` device reports the exact firmware string `v1.0`. Firmware `v1.7` keeps the `HID` controller. Any other AL string drops it. SL keeps its controller only for the exact string `v1.8`.
- Behavior: Uni Hub color is a vendor control OUT transfer, request type `40`, request `80`, value 0, timeout 1000 ms, at the channel action address. Channel 0 is `E300`. Colors are red, blue, green in a 192-byte payload, and a list longer than 64 is clamped. Channel 4 and above is rejected first. A stored fan count of `FF` is sent as one fan in the fan-count byte only. AL10 initialization writes `43` into the last byte and then overwrites it with `01`. Its fan-count packet is 16 bytes with `40` at byte 1 and no commit. Screen bulk writes use endpoint 1 and a 25 ms timeout. Each packet holds 20 `RGB` colors. A later shorter packet keeps the bytes it does not overwrite. More than 255 colors is rejected because the offset is one byte. Strimer direct mode ORs the zone into command `30` and stores red, blue, green. 85 colors would pass the end of the 255-byte report and are rejected. Direction 0 writes 1. Every other direction writes 0. A speed or brightness index of 5 or more is rejected before the mode report. GA II static color is a 64-byte report: packet type `83`, fixed byte `13`, both rings, mode 3, and red, green, blue. Uni Hub SL repeats each fan color across 16 `LED`s in red, blue, green order. Merged mode returns before a buffer when the channel is not 0. The native color write passes `sizeof` of the pointer, so the recorded write length is the pointer size rather than the 194-byte allocation. AL color uses command `30` plus the edge bit plus twice the channel, in red, blue, green order. More than 48 colors is rejected. SL Infinity start ignores the fan count and hardcodes byte 4 to `04`. SL V2 start stores `(channel << 4) + fan count` in byte 3 of a 353-byte report. This crate does not sleep the native 5 ms gaps.
- Safety: `probe-lianli` enumerates `HID` and `USB` and matches the file-scope rows. It does not open a device and does not read firmware, so it does not register AL10. `set-lianli-unihub` and `set-lianli-screen` require `--confirm-reversible-write` and exactly one matching `USB` device. `set-lianli-strimer`, `set-lianli-gaii`, `set-lianli-sl`, and `set-lianli-al` require `--confirm-reversible-write` and exactly one matching `HID` endpoint. The SL command uses brightness scale 1 because it does not read the current mode. Each command builds its report or control transfer, then refuses to open the device. No `HID` or `USB` device was opened during validation.
- Verification: 5/5 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `LianLiController` tree, including the detector.

## SteelSeriesController

- Rust package: `openrustygb-driver-steelseries`
- Vendor `1038` has 76 registrations. 53 match by interface and 23 require the full interface, usage page and usage tuple. Rival 3 Wireless `1830` uses interface 3, page `FFC0` and usage 1. Its single zone uses ID 4 without the Aerox radio flag. Rival 300 and Black Ops share product `1710` and interface 0.
- Behavior: Aerox 3 color is command `21` with mask `1 << zone` and `RGB` at `3 + zone * 3`. A zone that would write past the 65-byte report is rejected first. Aerox 5 accepts zones 0 through 3 only. Zone 3 uses command `26` and leaves the mask at `01`. Brightness and save for Aerox 5 are 65-byte reports whose first bytes are `23` and `11`. The native functions pass a 3-byte array with that length. This crate zero-fills the declared length. Aerox wireless ORs `40` into the command when the detector is the radio path. Brightness is divided by 10. Effect `05` sends command `22`. Any other effect sends nothing. Aerox 9 zone 3 uses command `26` and a zero zone byte. Rival 100 and 300 prepend a zero report id to a 9-byte body. Rival 700 `SetLightEffect` returns before a byte. Rival 600 writes 7 bytes directly, with no extra report id, and a zone of 31 or more is rejected. Rival 650 sends four 61-byte reports and puts the zone only in the third. Rival 700 color is a 579-byte feature report. Rival 3 color is 8 bytes. Rival 5 direct mode fills at most 10 colors in a 64-byte feature report. Brightness maps 88, 63, 38, and 13 to `64`, `32`, `19`, and `0C`. Rainbow off sends a zero report. Zone 10 and above are rejected before a color is stored. `Save` is empty because the mouse stores the current state itself. Sensei direct stores the color twice. Rainbow overwrites red with `FF` and leaves the green and blue that were written first. An unknown Sensei effect still sends the zero report. `QCK` needs two colors before it builds the 525-byte feature report and the 65-byte commit. Siberia sends four 16-byte reports with report id `01`. Arctis 5 sends six 37-byte reports. Arctis Nova 3 zone 0 is the right cup: effect byte 2 is `01`, select byte 2 is `02`, and apply command is `09`. Any other zone uses `00`, `01`, and `A3`. Speed 10 writes `94 02`. Speed 9 and any other unlisted speed write `0C 0D`. Apex direct uses packet id `3A` on Gen 1, `40` on Gen 2 and Gen 3, and `61` on the 2023 and Gen 3 wireless ids. Apex 9 TKL and Apex 9 Mini use a 513-byte report. The other Apex boards use 643. A short color list writes fewer keys. Apex Pro TKL `1614`, Apex 9 TKL, and Apex 9 Mini become Gen 3 when `GetVersion` is at least `1.19.7` after the first four characters are dropped. The command-line probe does not read firmware, so it keeps the product-id map. Apex M750 empty matrix slots are `FF 32 00`, and the third enable report keeps byte 7 from the second report. A key index past the color list is rejected first. Apex 8-zone adds the mode to command `21`. 21 colors would pass the end of the report and are rejected. T-zone sends brightness command `0A` and then reuses that buffer with command `0B`. 11 colors are rejected before either report. Old Apex sends five zones with alpha `08` in direct mode. A list that is not five zones is rejected first.
- Safety: `probe-steelseries` enumerates `HID` and matches vendor, product, interface, and usage page and usage when the row has them. It does not open a device. `set-steelseries-aerox3`, `set-steelseries-aerox5`, `set-steelseries-aerox-wireless`, `set-steelseries-rival`, `set-steelseries-rival3`, `set-steelseries-sensei`, `set-steelseries-qck`, `set-steelseries-siberia`, `set-steelseries-arctis5`, `set-steelseries-nova3`, `set-steelseries-apex`, `set-steelseries-apex-m`, `set-steelseries-apex8`, `set-steelseries-apex-tzone`, and `set-steelseries-old-apex` require `--confirm-reversible-write` and exactly one `HID` endpoint of that kind. `set-steelseries-rival5` requires `--confirm-persistent-write` because the native save function is empty and the mouse stores the current state. `save-steelseries` requires `--confirm-persistent-write`. Apex 8-zone save is empty in the native driver and has no save command here. Each command builds its report, then refuses to open `HID`. No `HID` device was opened during validation.
- Verification: 11/11 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `SteelSeriesController` tree, including the detector.

## RoccatController

- Rust package: `openrustygb-driver-roccat`
- Devices: one detector file with 27 compiled rows and a pre-detection hook that clears the Vulcan path set. Horde Aimo is `1E7D` / `303E`, interface 1, usage page `000B`, usage 0. The 13 Vulcan-family rows use `REGISTER_HID_DETECTOR_IP`, so usage is not part of the match. Magma, Magma Mini, Pyro, Vulcan Pro, Vulcan TKL Pro, Vulcan II, Vulcan II Max, and Turtle Beach Vulcan II register interface 1 and usage page `FF01`. Vulcan 100, Vulcan 120, Vulcan TKL, and Turtle Beach Vulcan II TKL register interface 1 and usage page decimal 11, which is `000B`. Turtle Beach Vulcan II TKL Pro is vendor `10F5`, product `5001`, interface 1, usage page `0001`. The registered row is the control interface. The LED interface is found by a second enumeration: Pro-family ids use LED interface 3 and page `FF00`, Turtle Beach TKL Pro uses LED interface 4 and page `FF00`, and the older keyboards use LED interface 3 and page `0001` with control page `000B`. Both handles must open or the detector closes whichever one opened and registers nothing. The other mice, mats, and the Elo headset use `REGISTER_HID_DETECTOR_IPU`, so usage must match. Burst Core and Burst Pro are interface 3, page `FF01`, usage 1. Burst Pro Air is interface 0, page `0001`, usage 2.
- Behavior: A Vulcan direct enable report is `15 00` plus the on byte, except Magma, Magma Mini, Pyro, Vulcan Pro, Vulcan TKL Pro, Vulcan II, Vulcan II Max, Turtle Beach Vulcan II, and Turtle Beach Vulcan II TKL Pro, which use `0E 05`, the on byte, and two zeros. Color writes are 65-byte LED reports. The logical length is 436 for the older keyboards, 64 for Magma, 378 for Pyro, 384 for Vulcan Pro, 396 for Vulcan II, 567 for Vulcan II Max, and 320 for Turtle Beach Vulcan II TKL Pro. The report count is that length divided by 64, rounded up. Protocol 2 writes `A1` and a 1-based packet number into every report. Protocol 1 writes them only into the first report. A length above 255 uses a 4-byte header. The length is big-endian only when the major version is at least 1 and the minor version is at least 16, so version 2.0 stays little-endian. Turtle Beach TKL Pro sets the channel stride to one more than the largest LED index and stores red, green, and blue in separate channels. An index greater than or equal to that stride is skipped. Other keyboards store a column of red, then green, then blue. An index that does not fit is rejected before a report is returned. The native code waits 20 ms after the writes. This crate does not wait. Horde Aimo sends 6 RGB triples in a 24-byte report `18` and stores the sum of the first 22 bytes as a little-endian checksum. Burst Core, Burst Pro, and Kone Pro share an 11-byte direct report `0D 0B`. Burst Pro Air sends report `06` with `01 4C 06 14` and one 5-byte slot per LED: a 1-based index, `FF`, and RGB. Kone Aimo stores 11 colors in a 46-byte report `0D 2E`, with a zero byte after each RGB triple. Kone Pro Air direct mode is a 16-byte `hid_write` whose first byte stays 0. Byte 2 is `10`, the mode is `09`, brightness `64` is written three times, and the speed is `0B`. Kone XP direct mode is a 122-byte report for 20 colors, each RGB followed by three `FF` bytes. Sense Aimo direct mode is report `03` with two RGBA colors and alpha forced to `FF`. Elo writes report `FF`, command `04`, and one RGB color at bytes 4 through 6. Kova updates a 28-byte profile. Off clears the two light bits and does not write the mode byte. Any other mode sets those bits and the mode. The checksum is the sum of the first 26 bytes. A short color list or a Kova profile that is not 28 bytes is rejected before a packet is returned.
- Safety: `probe-roccat` enumerates HID and matches vendor, product, interface, usage page, and usage when the row has one. It does not open a device and does not re-enumerate the Vulcan LED interface. `set-roccat-vulcan`, `set-roccat-horde`, `set-roccat-burst`, `set-roccat-burst-pro-air`, `set-roccat-kone-aimo`, `set-roccat-kone-pro`, `set-roccat-kone-pro-air`, `set-roccat-kone-xp`, `set-roccat-sense`, `set-roccat-elo`, and `set-roccat-kova` require `--confirm-reversible-write` and exactly one HID endpoint of that kind. The Kova command starts from 28 zero bytes because it does not read the current profile. Each command builds its report, then refuses to open HID. No HID device was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `RoccatController` tree, including the Vulcan layouts and the detector.

## MSIMotherboardController

- Rust package: `openrustygb-driver-msi-motherboard`
- Devices: one `MSIMotherboardControllerDetect.cpp` with 107 compiled `REGISTER_HID_DETECTOR_PU` rows. `ENABLE_UNTESTED_MYSTIC_LIGHT` is commented out, so the 13 product ids `3EA4`, `4459`, `7B10`, `7B94`, `7B96`, `7C42`, `7C70`, `7C85`, `7C88`, `7C89`, `7C96`, `7C99`, and `905D` are not detectors. Six `DUMMY_DEVICE_DETECTOR` comments (`7E12`, `7E16`, `7E24`, `7E26`, `7E27`, `7E49`) are not detectors either. The vendor is MSI `1462` except the Common and X870 rows, which use `0DB0` / `0076`. Every row except X870 uses usage page `0001` and usage `0000`. X870 uses the same vendor and product with usage page `FF00` and usage `0001`. The detector opens the HID path and reads a 200-byte feature report with id `52`. A length from 185 through 186 selects the 185-byte controller. A length from 162 through 163 selects 162. A length from 112 through 113 selects 112. Any other length, including 184, is the 761 candidate. That path first reads report `50` for 290 bytes, then sends report `51` with length 761. A send result greater than 0 constructs the controller. The name is `MSI ` plus the DMI mainboard. This crate does not read DMI. A 761 constructor that does not find that exact name throws `No Config Found For Board`, and the detector drops it. Any other exception is rethrown.
- Behavior: The 112-byte direct packet is report `52`. Zones are JRGB1, JRAINBOW1, JCORSAIR, and seven onboard LEDs, so the color list must contain 10 colors. `SetLedColor` writes only the first RGB triple. The second color stays 0. Onboard zone ids are incremented by one before the lookup, so the struct at offset 41 stays black and onboard colors land at offsets 51, 61, 71, 81, 91, and 101. The seventh onboard LED becomes zone 20, which `GetZoneData` does not contain, so that color is required and then dropped. Brightness 100 shifted left by 2 is 40 on the painted zones. Onboard LED 6 uses two extra shifts, so its flag byte is 160. Color flag bit 7 is set. The save byte at offset 111 stays 0. A list that is not 10 colors is rejected before a feature write. The 162-byte packet also uses report `52`. `SetZoneColor` writes both RGB triples. A zone at or above onboard LED 0 is written, and the next zone id is written too when it exists. An unknown product id uses 10 onboard LEDs and zone set 0. The 185-byte layout is zone-based, per-LED, or disabled. An unknown product id is disabled and is rejected before a byte is sent. A present resizable zone whose length is 0 contributes no color. A non-zero zone-based length contributes one color. Per-LED uses the supplied length. Zone-based rainbow and Corsair lengths above 30 are rejected. Per-LED rainbow 1 is limited to 200. Rainbow 2, rainbow 3, and Corsair are limited to 240. Per-LED sends the 185-byte enable report and then report `53` color packets. The header of report `53` starts `53 25`. This crate does not sleep between those reports. The 761 direct reports are id `51`, fixed byte `09`, then `08 00` for JAF and `04` with header `00`, `01`, or `02` for the three JARGB zones. The LED-count byte is 240. Colors are red, green, blue. A zone longer than 240 is rejected before a report. An index whose `index * 3 + 2` is greater than 240 is not written, and that color is still required in the list. Direct updates do not set the save byte. Non-direct 112 save sets that byte only when `Update` is called with save true, and a direct update ignores the flag.
- Safety: `probe-msi-motherboard` enumerates HID and matches vendor, product, usage page, and usage. It does not open a device, read report `52`, or send the 761-byte confirmation. `set-msi-motherboard-112`, `set-msi-motherboard-162`, `set-msi-motherboard-185`, and `set-msi-motherboard-761` require `--confirm-reversible-write` and exactly one matching HID endpoint. Each command builds its feature report, then refuses to open the device. No HID device was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `MSIMotherboardController` tree, including the 112, 162, 185, and 761 controllers and the detector.

## ENESMBusController

- Rust package: `openrustygb-driver-ene-smbus`
- Devices: four detector files. `ENE SMBus DRAM` is one `REGISTER_I2C_DETECTOR` on `IF_DRAM_SMBUS`. Vendor `0` and `FFFF/FFFF` do not match. The sixteen addresses, in order, are `70` through `77`, `4F`, `66`, `67`, and `39` through `3D`. Before the scan, slots 0 through 7 remap through the controller at `77`. A negative receive-byte at `77` stops the remaining slots. Each slot skips addresses whose receive-byte is zero or positive and writes the first address whose receive-byte is negative. The writes are slot index at `80F8` and the address shifted left by one at `80F9`. Every DRAM address is then tested, and each attempt waits 1 ms, including a failure. `ASUS Aura SMBus Motherboard` is one `REGISTER_I2C_DETECTOR` on `IF_MOBO_SMBUS` whose subsystem vendor is `ASUS` `1043`, `0`, or `FFFF`. Vendor `0` matches every device, and `FFFF/FFFF` matches. The addresses are `40`, `4E`, and `4F`. Each attempt waits 1 ms. The device name is `ASUS ` plus the DMI mainboard. This crate does not read DMI. The GPU list is 171 `REGISTER_I2C_PCI_DETECTOR` rows, all at address `67`, all with subsystem vendor `1043`. The `(vendor, device, subdevice)` triples are unique. The first is the ROG STRIX RTX 3050 Gaming (`10DE` / `2507` / `8872`). The last is the TUF RX 9070 XT Gaming OC (`1002` / `7550` / `0613`). A GPU row is kept only when the address test passes. There is no extra pause. `ASUS ROG Arion` matches a SCSI vendor prefix `ROG` and a product prefix `ESD-S1C`, then opens the SCSI path. The controller address is `67` and the type is storage. `XPG Spectrix S40G` is registered on Linux and Windows. Linux opens `/sys/class/nvme/nvmeN/model` in order and stops at the first open failure, so a missing `nvme0` hides `nvme1`. The model compare is 17 bytes, `XPG SPECTRIX S40G`. A failed read leaves a zeroed buffer and continues. A match opens `/dev/nvmeN` only when the descriptor is greater than 0. Windows searches DOS devices for `SCSI#Disk&Ven_NVMe&Prod_XPG_SPECTRIX_S40#` and lowercases the path. The address test is the same for DRAM, motherboard, and GPU. A negative receive-byte falls through to a byte read at command `00`. Either result must be zero or positive. Registers `A0` through `AF` must then equal `0` through `15`. The compare is exact, so `256` does not match `0`. The 16 bytes at `1030` are rejected only when `strcmp` sees `Micron` followed by `0`.
- Behavior: A register select writes command `00` with the register byte-swapped, so `8021` is word `2180`. A byte write then uses command `01`. A block write uses command `03`. A block result of exactly `-1` falls back to command `01` for each byte and does not select the register again. Any other result, including `-2`, keeps the block. The `SMBus` block limit is 3. Arion and Spectrix use 24. Arion sends a 16-byte `CDB` starting `EC 41 53`, with the register in natural byte order at bytes 3 and 4 and the length at byte 13. The controller address is not in the `CDB`. An Arion read returns 0 and sends nothing. Spectrix uses admin opcode `FA` for a read and `FB` for a write. `CDW12` is the swapped register in the high half and the address shifted left by one in the low half, so address `67` contributes `CE`. Read `CDW13` is `81100001`. Byte-write `CDW13` is `01100001`. Block `CDW13` is `03100000` plus the length. Windows uses those same opcodes and dwords. The version string is 16 bytes from `1000` and is matched with `strcmp`. `LED-0116`, `DIMM_LED-0102`, `AUMA0-E8K4-0101`, and every unknown name, including a known name with an extra suffix, use direct `8000`, effect `8010`, and channel base `13`. `AUDA0-E6K5-0101` uses direct `8100`, effect `8160`, and channel base `13`. `AUMA0-E6K5-0104`, `0105`, `0106`, and `ROG STRIX ARION` use channel base `1B`. `AUMA0-E6K5-0107`, `1107`, `1110`, `1111`, `1113`, and `1114` use channel base `1B` and take the LED count from offset `03`. `AUMA0-E6K5-0008` uses channel base `13` and offset `03`. The other versions take the LED count from offset `02`. Mode 14 is registered only for `AUDA0-E6K5-0101` when one of the first eight channel bytes is `0E`. Arion does not read the name or the table. It stores 4 at offsets `02` and `03` and the version `ROG STRIX ARION`. Its channel name is always `SSD`. Other names are Audio `84`, Backplate `88`, Back I/O `85`, Center for both `82` and `83`, DRAM for `05`, `0E`, and `8A`, PCIe `8B`, RGB Header for both `86` and `91`, and RGB Header 2 for `87`. Anything else is Unknown. A zone count is the byte at `03` plus the zone index. Count 0 is skipped. Zones with the same name add their counts, so header 3 merges into RGB Header. More than one LED is linear. LED labels are the zone name, ` LED `, and a 1-based number. The color LED count can differ from the sum of the zone counts. Colors are stored red, blue, green. Direct colors are split at the block limit and do not apply. Effect colors use the effect register and then write apply `01` at `80A0`, even when the LED count is 0. A color list whose length is not the LED count is rejected before a transfer. A block size of 0 with LEDs remaining is rejected before a transfer. Direct mode writes `8020` as 1 and then apply. Every other mode writes mode `8021`, speed `8022`, direction `8023`, apply, direct `0`, and apply again. Speed is written only when the mode has the speed flag. Otherwise the speed byte is 0. Speed is not clamped, and the UI minimum `04` is slower than the maximum `00`. Right writes direction 1. Left and every other direction, including up, write 0. Modes without the direction flag write 0. Random color remaps chase `09` to `0A`, breathing `02` to `06`, and chase fade `07` to `08`. Save writes `AA` to `80A0` after that mode update. The manual-save flag is off unless the settings key `enable_save` is true. Double fade does not receive that flag even when the setting is true. The Chase direction line assigns Chase Fade again, so Chase stays at 0. A non-zero direct byte selects the Direct UI mode. Wire `0A`, `06`, and `08` display as chase, breathing, and chase fade with random color. Wire `0B` is not a UI mode. A mode that is not registered leaves the index at 0, and index 0 reads the direct color bank. Any other index reads the effect bank. Red is the first byte, blue is the next, and green is the one after that. A version containing `DIMM_LED` or `AUDA` is vendor ENE. `ROG STRIX ARION` is ASUS even when the location contains `NVMe:`. Any other `NVMe:` location is XPG. Everything else is ASUS. The location is the interface string plus `, address 0xNN`. The description is ENE SMBus Device. DRAM is named ENE DRAM. This crate records the 1 ms pauses and does not wait.
- Safety: `probe-ene-smbus` reads PCI sysfs, NVMe model files, and SCSI vendor and model strings. It stops the NVMe scan at the first missing model file. It does not remap DRAM, read ENE registers, or open a SCSI or NVMe device node. `set-ene-direct`, `set-ene-effect`, and `set-ene-mode` require `--confirm-reversible-write` and exactly one PCI candidate of the requested kind. `save-ene` and `save-ene-direct` require `--confirm-persistent-write` and exactly one PCI candidate of that kind. The commands do not read the version string or the settings key, so the version and mode are arguments. They build the success-path block, not the `-1` fallback, then refuse the `SMBus` write. `set-ene-arion-direct` requires `--confirm-reversible-write` and exactly one Arion SCSI candidate. It builds the `CDB` for the four hard-coded LEDs, then refuses to open SCSI. `set-ene-spectrix-effect` requires `--confirm-reversible-write` and exactly one Spectrix model. It builds the admin command, then refuses to open the NVMe node. No bus, SCSI device, or NVMe node was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ENESMBusController` tree, including the DRAM, motherboard, and GPU detectors, both Spectrix detectors, and the Arion detector.

## ASRockSMBusController

- Rust package: `openrustygb-driver-asrock-smbus`
- Devices: two detectors. The motherboard detector is one `REGISTER_I2C_DETECTOR` named ASRock Motherboard SMBus Controllers. The log label is misspelled `ASRock SMBus Detectector` and is not the detector name. The bus must pass `IF_MOBO_SMBUS` and the subsystem vendor must be ASRock `1849`. Vendor `0` matches every device. `FFFF/FFFF` matches. The other twelve pairs are AMD `1022:790B` and Intel `8086` devices `3A30`, `A123`, `2085`, `A2A3`, `A323`, `06A3`, `A3A3`, `43A3`, `7AA3`, `7A23`, and `7F23`. The address is `6A`. A quick write must be zero or positive before the firmware block is read. The read is register `00`. The length compare is exact, so `258` is not 2. Byte 0 is the major and byte 1 is the minor. On a little-endian host the version word is `(byte0 << 8) | byte1`. Major `01` is ASR RGB, `02` is Polychrome V1, and `03` is Polychrome V2. Any other major, including 0, creates no controller. The firmware string is `major.minor` with no zero padding. The detect log prints the same bytes with `%02d`. The device name is `ASRock ` plus the DMI mainboard. This crate does not read DMI. The GPU detector is one `REGISTER_I2C_PCI_DETECTOR` named ASRock Radeon RX 9070 XT Steel Legend. The row is AMD `1002`, Navi 48 `7550`, subsystem vendor `1849`, subsystem device `5403`, address `36`. A quick write must be zero or positive, and channel discovery must find at least one channel, or the controller is deleted.
- Behavior: The location string is `I2C: ` plus the bus name and `, address 0xNN`. ASR is described as ASRock ASR RGB LED Device. It has one single zone and one LED, both named Motherboard. Its eight modes all have automatic save. Off is `10` and writes no payload. Static is `11` and music is `17`; both write three RGB bytes. Breathing `12`, strobe `13`, and spectrum cycle `14` write RGB plus speed. Random `15` and wave `18` write speed only. An unknown mode uses the static path and writes three RGB bytes to a register equal to the mode value. `ASRLED_NUM_MODES` stays 8. Speed minimum `05` is slower than maximum `00`, and the default is `03`. Speed is not clamped. The mode register is `30`. When the mode is not Off, LED select `31` is written first. A non-zero LED value replaces the index. Setup leaves that value at 0. Each block waits 1 ms, including Off, which waits once and writes no select and no payload. Polychrome V1 is described as ASRock Polychrome v1 Device. Zone names are RGB LED 1 Header, RGB LED 2 Header, PCH, IO Cover, Audio, and Addressable Header. A zone is created only when its count is greater than 0. Each created zone is a single zone with one LED whose value is the hardware zone index. The addressable zone keeps a maximum of `64`. Register `33` must return length 6 or every count stays 0. Register `35` must return length 1 or the ARGB order stays 0. Byte 1 means GRB. A zone of 6 or more is rejected before a byte is built. The mode script writes set-all `32` as 0, selects the zone, then writes the mode. It does not write speed there. Breathing, strobe, spectrum, and `19` through `1F` (spring, meteor, stack, cram, scan, neon, and water) then write four bytes. Random `15`, wave `18`, and rainbow `20` write speed only. Static and music write three RGB bytes. Music has no color flag, and the color path still sends RGB. Off writes nothing and still records the trailing 1 ms. All sixteen color modes have automatic save. ARGB Header Config is a seventeenth registered mode at `35`, despite `POLYCHROME_V1_NUM_MODES` staying 16. Direction 0 writes order 0. Any other direction writes 1. The size write replaces zone-count slot 5 and keeps the other five bytes. The readback matches only when the length is exactly 6 and every byte matches, so length `262` fails. Breathing speed minimum `0A` is slower than maximum `02`. Speed is not clamped. Polychrome V2 is described as ASRock Polychrome v2 Device. Its zone order is RGB LED 1 Header, RGB LED 2 Header, Audio, PCH, IO Cover, and Addressable Header. Zones with a count above 0 are created. The addressable zone is forced to one LED, and that LED's value is `19`. Other zones use the hardware count, linear when the count is greater than 1. LED labels are the zone name plus a 1-based number. A non-zero LED value replaces the index, so the addressable LED always sends `19`. There are 14 modes and no music mode. Wave is `17`, the same byte as ASR music. Spring is `18`, the same byte as ASR wave. Rainbow is `1E`. Spectrum cycle is `14`. The mode script writes register `30`, then writes register `32` with length 0, then writes speed to a register equal to the mode unless the mode is Off or Static. Off, rainbow, and spectrum write no color and add no color delay. Every other mode selects the LED and writes three RGB bytes to register `34`, not the speed byte. Every V2 mode has automatic save. Resize is empty. The GPU is described as ASRock GPU RGB Controller. Direct is the only mode. It has per-LED color and no save. Channel discovery writes raw command `14` subcommand `01`, waits 20 ms, then reads. A negative enable write stops before that read. It then writes subcommand `02` and waits 20 ms. A negative count write stops before the channel loop, so a valid bitmap still yields no channels. Channel bits are response bytes 4 and 5. For each set bit `i` in 0 through 15, the LED count is `response[4 + i]`, which may be 0. A missing byte is read as 0. Channel 3 is ARGB Header, 6 is Top Side, and 7 is Fan. Every other index is `Channel N`. Each zone is still a single zone with one LED. The color packet is 12 raw `I2C` bytes: `10 00`, the channel, then `01 R G B 80 FF 00 1A`. Data after the header is capped at 9 bytes. A short color list is rejected before a packet is built. This crate records the 1 ms and 20 ms pauses and does not wait.
- Safety: `probe-asrock-smbus` reads PCI sysfs only. It does not quick-write, read firmware, or read GPU channels. `set-asrock-asr`, `set-asrock-v1`, `set-asrock-v1-argb`, and `set-asrock-v2` require `--confirm-persistent-write` and exactly one motherboard SMBus candidate. They do not read the firmware major, so the command selects the protocol. The ASR command passes LED value 0. The V1 ARGB command does not read register `33`; the six zone counts are arguments, and the size replaces slot 5. `set-asrock-gpu` requires `--confirm-reversible-write` and exactly one Steel Legend PCI row. It does not read channel counts, so the channel object it builds records 0 LEDs while the packet still uses the channel index. Each command builds its script, then refuses the `SMBus` or raw `I2C` write. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ASRockSMBusController` tree, including the motherboard detector and the GPU detector.

## MSIGPUController

- Rust package: `openrustygb-driver-msi-gpu`
- Devices: 125 `REGISTER_I2C_PCI_DETECTOR` rows at address `68`, split across two detector files. The subsystem vendor is MSI `1462` on every row. The 125 `(vendor, device, subdevice)` triples are unique. V1 has 82 rows. The first is the GTX 1070 Gaming X (`10DE` / `1B81` / `3306`) and the last is the RX 7900 XT Gaming Trio Classic (`1002` / `744C` / `5201`). V2 has 43 NVIDIA rows. The first is the RTX 4060 Gaming X (`2882` / `5160`) and the last is the RTX 5090 SUPRIM LIQUID SOC (`2B85` / `5300`). Several names are shared by more than one row. V1 creates a controller only when the vendor is not NVIDIA or the `I2C` port is 1, and the vendor is not AMD or the bus name starts with `AMD ADL`, `AMDGPU DM i2c OEM bus`, or `AMDGPU i2c bit bus OEM 0x97`. The prefix match is case-sensitive. V2 creates a controller only when the vendor is not NVIDIA or the port is 1. It does not check the AMD prefix. A vendor that is neither NVIDIA nor AMD passes both runtime gates.
- Behavior: The location string is `I2C: ` plus the bus name and `, address 0x68`. V1's description is the detector name. V2's description is `MSI GPU V2 Device`. Both zones are named GPU and are single zones. V1 reports a minimum and maximum of 1 LED and a count of 3. Its LED names are Color 1, Color 2, and Color 3. V2 reports a count of 1 and names the LED Color. V1 reads the current colors during setup. V2 does not, and it starts the LED at red and rewrites mode-specific colors to red, green, and blue. Speed indexes 0, 1, and 2 write `04`, `02`, and `01`. An unknown speed byte reads back as index 0. An index above 2 is rejected before a byte is built. Brightness is multiplied by 20 and stored as the low byte, so 13 writes 4. V1 brightness runs from 0 to 5. V2 brightness runs from 1 to 5. The default is 5. V1 has 20 modes and Off is last. Off has only manual save, so a mode update writes nothing. Direct has brightness and no speed. Doubleflashing's default speed is 0. Fadein's UI name is `Fadein`. Rhythm's wire value is `0B`. A mode read keeps the low byte. No match leaves the active mode at 0. LED updates are skipped unless more than 33 ms have passed. This crate does not keep a clock. When the update runs it writes register `26` as 0. Fadein then writes colors 2 and 3. Every other mode writes color 1 only. A short color list is rejected before that first byte. V2 has 18 modes. Off is first. Direct uses the static value `13`. Rainbow Wave and Wave both use rainbow `08`, and Magic and Color Cycle both use `07`. The specific-color flag chooses the color path. Stack and Rhythm are omitted for six PCI ids: 4060 Ti 16GB Gaming X Slim White, 4070 SUPER Gaming X Slim, 4070 Ti SUPER Gaming X Trio White, 4080 SUPER Gaming X Trio, and both 4080 and 4080 SUPER Gaming X Slim White rows that share subsystem device `511A`. Rhythm's V2 value is `0C`. An unset direction is 0, which is left. Left writes control `02`, or `03` when the rainbow path also programs colors. Any other direction writes `00`, or `01` with the color bit. Color Cycle writes control `01` and three blocks. The block bytes are blue, green, red. Breathing and Fade In write two blocks and not the third. Direct and the other per-LED modes write byte registers `30`, `31`, and `32` from the LED color, not a block. Streaming, Lightning, and Off write the unknown register `2E` as 0 and idle mode `1C`, and Off then writes mode `01`. An unlisted mode writes idle, then off, then the real mode after brightness. Every V2 byte or block write waits 20 ms. This crate records that and does not wait. A single-LED V2 update writes nothing. V1 save writes register `3F` as 1. V2 save writes it as 0. There is no automatic save.
- Safety: `probe-msi-gpu` reads PCI sysfs only. It does not check `I2C` port 1 or the AMD bus name and does not read registers. `set-msi-gpu` and `set-msi-gpu-colors` require `--confirm-reversible-write` and exactly one V1 card. `save-msi-gpu` requires `--confirm-persistent-write` and exactly one V1 card. `set-msi-gpu-v2` requires `--confirm-reversible-write` and exactly one V2 card. `save-msi-gpu-v2` requires `--confirm-persistent-write` and exactly one V2 card. Each command builds its registers, then refuses the `SMBus` write. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `MSIGPUController` tree, including both V1 and V2 detectors.

## KingstonFuryDRAMController

- Rust package: `openrustygb-driver-kingston-fury-dram`
- Devices: five `REGISTER_I2C_DRAM_DETECTOR` rows. DDR4 is named Kingston Fury DDR4 DRAM and is registered for JEDEC `0117` and `300F` with SPD type 12. DDR5 is named Kingston Fury DDR5 DRAM and is registered for JEDEC `0117`, `300F`, and `3011` with SPD type 18. The detector runs only on an `IF_DRAM_SMBUS` controller. The twelve pairs are AMD `1022:790B` and Intel `8086` devices `3A30`, `A123`, `2085`, `A2A3`, `A323`, `06A3`, `A3A3`, `43A3`, `7AA3`, `7A23`, and `7F23`. Vendor `0` and `FFFF/FFFF` do not match. DDR4 addresses start at `58` and DDR5 addresses start at `60`, plus the SPD slot index. The signature writes apply `53`, then reads word registers 1 through 4. Each read retries up to three times while the result is negative or `FFFF`, and waits 10 ms after every read. The high byte must spell `FURY`. A negative begin returns an error and does not write the end byte. A letter that stays negative also returns an error without the end byte. A mismatched letter still writes end `44` and does not read the model. A passing signature reads model register `06`. The model is the low 8 bits of `word >> 8`, so `12100` matches DDR4 Beast White `21`. DDR4 accepts `21` and `23`. DDR5 accepts `10`, `11`, `12`, and `15`. An I/O error waits 10 ms and retries the whole signature up to three times. A model mismatch does not retry. This crate does not sleep.
- Behavior: `FURY_SYNC` is not defined, so Countdown is not registered and the preamble index is always 0. The preamble argument that would suppress sync for Rain, Firework, and Direct is unused. DDR4 has 10 LEDs per stick. Any other base, including DDR5 `60`, has 12. The zone is `Fury Slot N` and each LED is `Fury Slot N, LED M`, both 1-based. The location is `I2C: ` plus the bus name and `, addresses [0xNN,...]`. An empty slot list leaves the bracket unclosed. The wire mode is the low byte of the UI value. Rainbow and Spectrum are both `01`, but Spectrum writes delay 4 while Rainbow writes delay 0. Slide, Slither, Teleport, and Wind share wire `05`. Comet, Rain, and Firework share wire `06`. Breath writes `03` only when the color mode is specific. Every other Breath color mode writes `13`. A cached mode read that already equals the wire byte skips the preamble, so Rainbow and Spectrum do not resend the index when the stick is already in `01`. A failed mode read looks like mode 0 and is not cached. `SMBus` byte transfers retry five times. The pauses are 30, 60, 90, 120, and 150 ms. A failed write does not enter the cache. A cache hit does not write and does not add the 10 ms group pause. Begin, index, and end bypass the cache. Static forces direction `01`, delay 0, and speed 0. Rhythm, Breath, and Dynamic force direction `01` and delay 0, then Rhythm rewrites delay 3. Slither writes delay 12 and the eight alternating directions, then length 12. Teleport writes delay 0, the same directions, and length 3. A direction vector shorter than the slot count writes nothing for that register, so nine slots skip Slither's directions. Rain writes length 3. Firework writes length 7. Slide writes delay 3 and length 4. Wind writes delay 0 and length 12. Comet writes delay 0 and length 7. Prism writes delay 2. Up writes direction `01`. Every other direction, including down and left, writes `02`. That overwrite happens after the fixed direction, so a matching cache hit skips the second write. Dynamic writes speed 0, hold `speed >> 8` and 1, and fade `(speed * 5) >> 8` and 1. Speed 300 therefore writes hold 1 and fade 5. Breath writes speed 0, `speed * 3`, `speed`, `speed`, `speed * 3`, hold 1, and brightness 100, 64, and 0. Speed 100 writes 44 for the slow steps. Rain adds offsets 11, 0, 15, and 9. Firework adds 15, 0, 19, and 4. The sums keep only the low byte. Mode colors write nothing when the list is empty or longer than 10. Background modes drop the last color into registers `23`, `24`, and `25`. One color on those modes writes the background and no mode colors. Twelve colors write the background and skip the mode colors because eleven exceeds 10. Direct colors are red, then blue, then green. A direct list that is not one color per LED writes none of those registers, while brightness, slot count, and the end byte still go out. Slot count is the number of sticks up to 4, then 4. Brightness and speed are not clamped. There is no automatic save and no separate save command. A zone or single LED update sends the whole device.
- Safety: `probe-kingston-fury` reads PCI sysfs only. It does not read SPD and does not test the Fury signature. `set-kingston-fury` requires `--confirm-reversible-write` and exactly one DRAM PCI candidate. It builds the register script, then refuses the `SMBus` write. No bus was opened during validation.
- Verification: 5/5 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `KingstonFuryDRAMController` tree, including the detector.

## CorsairDRAMController

- Rust package: `openrustygb-driver-corsair-dram`
- Devices: one `REGISTER_I2C_DETECTOR` named Corsair DRAM. It accepts only an `IF_DRAM_SMBUS` controller. The twelve pairs are AMD `1022:790B` and Intel `8086` devices `3A30`, `A123`, `2085`, `A2A3`, `A323`, `06A3`, `A3A3`, `43A3`, `7AA3`, `7A23`, and `7F23`. Vendor `0` and `FFFF/FFFF` do not match. Addresses are scanned from `58` through `5F`, then `18` through `1F`. Register `43` must be non-negative and equal `1A`, `1B`, or `1C`. A negative result fails before that compare, so `11A` does not match `1A`. Register `44` must equal `01`, `03`, or `04`. That compare has no sign check. The detector sleeps 10 ms after every address, including a failed one, and registers every matching address. This crate does not sleep.
- Behavior: The constructor reads device information before any lighting command. It writes `61` and `21` as zero, reads register `40` thirty-two times, and compares `CRC-8/SMBUS` with register `42`. A mismatch is only logged. Parsing still runs. Each read keeps its low 8 bits, so `-1` becomes `FF` and `11A` becomes `1A`. The vendor id is bytes 0 and 1, the product id is bytes 2 and 3, the firmware string is `byte9.byte8.build` with the build little-endian and no zero padding, and the protocol is byte 28. The product-id search breaks only the inner slot loop. A later row with the same id overrides an earlier row. An unknown non-zero id stays on row 0, Vengeance RGB Pro DDR4, 10 LEDs, not reversed. Product id 0 matches the unused zero slots and ends on the last row that still has one, Vengeance RGB RS DDR5. The nine rows are Vengeance RGB Pro DDR4 (`0100`/`0101`, 10), Dominator Platinum RGB DDR4 (`0200`/`0201`, 12, reversed), Vengeance RGB Pro SL DDR4 (`0300`/`0301`, 10), Vengeance RGB RS DDR4 (`0400`/`0401`, 6), Dominator Platinum RGB DDR5 (`0600`/`0601`, 12, reversed), Dominator Titanium RGB DDR5 (`0800`/`0801`/`0810`/`0811`, 12, reversed), Vengeance RGB DDR5 (`0700`/`0701`/`0900`/`0901`/`0910`/`0911`, 10), Vengeance Shugo Series DDR5 (`0A00`/`0A01`/`0A10`/`0A11`, 10), and Vengeance RGB RS DDR5 (`0B00`/`0B01`, 6). The location string is `I2C: ` plus the bus name and `, address 0xNN`. The zone is `Corsair DRAM`. LED names are `Corsair DRAM LED ` plus a 0-based index. The header marks effects unsupported, and the controller registers them. Direct is added only when the protocol is at least 4. Its value is the dummy `DD`, it has per-LED color, and it does not automatically save. The other modes are Custom `10`, Color Shift `00`, Color Pulse `01`, Rainbow Wave `03`, Color Wave `04`, Visor `05`, Rain `06`, Marquee `07`, Rainbow `08`, and Sequential `09`. There is no mode `02`. `CORSAIR_DRAM_NUMBER_MODES` stays 10. Every non-Direct mode has automatic save. Rainbow and Rainbow Wave leave brightness at 0 because the mode constructor zeros it. Speed runs from 0 to 2 and is not clamped. Random is true only when the color mode equals random, not because the random flag is set. The effect byte is 0 for random and 1 for custom. Direction left, right, up, down, horizontal, and vertical map to `02`, `03`, `00`, `01`, `03`, and `01`. Vertical and down share `01`. Horizontal and right share `03`. An unlisted direction stays 0. Direction 0 is left, so Marquee and Rainbow send `02`, not 0. A mode-specific list of exactly two colors copies both. Any other non-empty length copies the first and leaves the second black, including three colors. An empty specific list is rejected before a byte is built. `SetDirect` follows the mode name `Direct`, then `SetEffect` overwrites the flag from the mode value. Value `DD` writes nothing. Other values write a 20-byte body: mode, speed, random byte, direction, first color, brightness, second color, brightness, and eight zeros. The body is sent as reset `0B`, start `21`, then register `20` once per byte. Apply `82` with id 1 runs only when the device checksum matches. `WaitReady` then reads register `30` up to five times. Ready means the result is non-negative and bit `08` is clear. A negative result whose low byte looks idle is not ready. Each failed poll waits 10 ms. This crate does not wait. `DeviceUpdateMode` then waits 15 ms. This crate records that and does not wait. Direct colors are ignored, with no packet, when the protocol is below 4, even if the color list is short. At protocol 4 or newer, a short list is rejected before a byte is built. The packet length is `LED count * 3 + 2`. Byte 0 is the LED count. The comment calls that byte a command of `0A` or `0C`, which are the counts of the 10-LED and 12-LED modules. A 6-LED module sends `06`. Colors follow in RGB order, reversed when the model says so, and the last byte is `CRC-8`. The first transfer is always a 32-byte block at register `31`. When the packet is shorter than 32, the native call still requests 32 and reads past the buffer. This crate keeps the defined prefix and records the requested length as 32. Register `32` is written only when the first block returns non-negative and the packet is longer than 32. A negative first result skips that second block and uses the word fallback for the packet only. Groups start at register `90` and later groups use `A0`. Up to five bytes are packed, with the third byte split across the two register nibbles. The second word is written only when its register is non-zero, so a one-byte or two-byte tail writes one word and a three-byte tail still writes a zero second word. Non-direct colors are `RGB` plus `FF` per LED, with the same reverse index. The same reset and start sequence sends them. Apply `82` with id 2 runs only when the checksum matches, and then `WaitReady` runs. A negative byte-write result does not stop the remaining bytes. A zone or single-LED update sends the whole color vector. There is no separate save command.
- Safety: `probe-corsair-dram` reads PCI sysfs only. It does not read registers `43` or `44`, does not read device information, and does not sleep. `set-corsair-dram-direct` requires `--confirm-reversible-write` and exactly one DRAM PCI candidate. It builds the direct packet for a non-negative first block, then refuses the `SMBus` write. `set-corsair-dram-colors` and `set-corsair-dram-effect` require `--confirm-persistent-write` and exactly one DRAM PCI candidate. Each builds its buffer, then refuses the `SMBus` write. Direct is rejected on the effect command because that command is the automatic-save path. No bus was opened during validation.
- Verification: 8/8 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CorsairDRAMController` tree, including the device table and the detector.

## PowerColorGPUController

- Rust package: `openrustygb-driver-powercolor-gpu`
- Devices: 11 `REGISTER_I2C_PCI_DETECTOR` rows. The vendor is `AMD` `1002`, the subsystem vendor is PowerColor `148C`, and the address is `22` on every row. The first eight rows are V1. The first is the RX 5700 (`731F` / `2399`) and the RX 5700 XT shares that device id with subsystem device `2398`. The two RX 6900 XT rows share that name and differ by device `73BF` and `73AF`, both with subsystem device `2408`. The last V1 row is the RX 6900 XT Ultimate (`73AF` / `2414`). The last three rows are V2: RX 7900 XTX (`744C` / `2422`), RX 9070 XT (`7550` / `2435`), and RX 9070 (`7550` / `2436`). The 11 `(device, subdevice)` pairs are unique. Both detectors read the magic block only when the bus name starts with `AMD ADL`, `AMDGPU DM i2c OEM bus`, or `AMDGPU i2c bit bus OEM 0x97`. The match is a case-sensitive prefix. V1 reads register `90` and accepts only `01 05 00`. V2 reads register `82` and accepts that same value or `01 32 00`. The length compare is exact, so `259` does not match 3. A rejected bus does not read. V1 sync is present only when the PCI device is greater than Navi 10 `731F`. The RX 5700 rows do not have it.
- Behavior: Every register access is a 3-byte block. V1 waits 32 ms afterward and V2 waits 50 ms. This crate does not wait. The location string is `I2C:` with no space before the bus name. V1 has one zone and one LED, both named GPU. `SetLEDColor` writes register `02 + led`. The comparison is greater than 12, so index 12 writes the all-LED register `0E` and index 13 writes nothing. A negative index still forms a register. `GetLEDColor` reads register `82` for every in-range index and does not use the index to choose the register. `DeviceUpdateLEDs` writes the all-LED register only. Meteor and ripple write the mode color only when it is not black, and they do that before the mode write. Sync writes `{1, 0, 1}` to register `12` and does not write the mode register. Every other mode writes `{0, 0, 0}` to register `12` and then mode, brightness, and speed to register `01`. A non-zero sync byte selects sync only when the card has that mode, and the returned brightness and speed are 0. V1 speed minimum `64` is slower than maximum `00`. V2 has Stripe 1, Stripe 2, a 2 by 7 Hellstone matrix whose second row runs from 13 down to 7, and Devil. That is 24 LEDs, named with a 1-based suffix. Sync is always a mode and its UI index is 10. Its name is `Sync with motherboard`, while the V1 name capitalizes Motherboard. `SetMode` for sync only writes `{1, 1, 1}` to register `04`. Every other mode writes `{0, 0, 0}` there and then the mode bytes to register `01`. Sync is read as true only when all three bytes are non-zero. A true sync read forces active mode 10. A mode byte below 10 selects that index. A mode byte of 10 or more keeps the previous index. The mode read's brightness and speed are still copied onto the selected mode, including sync. `SetLedColor` skips index 24 or more. `GetLedColor` reads LED 0 for those indexes. A negative index is not redirected. An all-identical color list, including a single color, writes register `30` and then register `31`. A mixed list must contain 24 colors, and only colors that differ from the previous copy are written. A missing previous entry counts as changed. An empty list is rejected before a byte is built. V2 speed minimum `FF` is slower than maximum `00`. Brightness is not clamped. There is no separate save command. Every mode has automatic save. A failed register write does not stop the next register.
- Safety: `probe-powercolor-gpu` reads PCI sysfs only. It does not read the magic register and does not check the `AMD` bus name. `set-powercolor-v1-mode`, `set-powercolor-v1-color`, `set-powercolor-v2-mode`, and `set-powercolor-v2-colors` require `--confirm-persistent-write` and exactly one PCI card of that protocol. Each command builds the registers, then refuses the `SMBus` write. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `PowerColorGPUController` tree, including both Red Devil versions and the detector.

## EVGAAmpereGPUController

- Rust package: `openrustygb-driver-evga-ampere-gpu`
- Devices: 60 `REGISTER_I2C_PCI_DETECTOR` rows. The vendor is NVIDIA `10DE`, the subsystem vendor is EVGA `3842`, and the address is `2D` on every row. The first row is the RTX 3060 Ti FTW3 Gaming (`2486` / `3665`). The last row is the RTX 3090 Ti FTW3 Ultra Hybrid Gaming (`2203` / `4988`). The two RTX 3070 FTW3 Ultra LHR rows share that name and differ by subsystem device `4767` and `4467`. The 60 `(device, subdevice)` pairs are unique. Firmware is read only when the `I2C` port id is 1. The read is a 6-byte block at register `B1`. The returned length is stored in a `u8` before it is compared, so `262` matches 6 and `-1` does not. Bytes 4 and 5 become the decimal version `1.MM.mm`. An empty version drops the controller. A 10-byte read at `C0` stores zone modes in bytes 1 through 4, LED counts in bytes 5 through 8, and sync in byte 9. A short read zeros the modes and counts and leaves sync unwritten. `GetDeviceModes` then always sends the enable block.
- Behavior: A zone is created only when its LED count is greater than 0. The names are Front Logo, End plate Logo, Back Logo, and Addressable Header. Each created zone is a single zone with one LED, even when the hardware count is 60. The UI modes are Off `00`, Direct `01`, Breathing `02`, Spectrum Cycle `03`, Color Cycle `04`, Rainbow Wave `05`, Wave `06`, Star `07`, and Color Stack `08`. Spectrum cycle and wave OR the brightness flag twice. Speed is not clamped, and every speed minimum is numerically larger than its maximum. Brightness runs from 0 to `FF` and defaults to `FF`. `SetZone` writes nothing for Off and for an unknown mode. Static is 5 bytes at `C1 + zone`: length 4, brightness, red, green, blue. Breathing is 10 bytes at `C5 + zone`. A color count of 1 forces the second color to black. Any other count writes the stored second color, including count 0. Rainbow, rainbow wave, and star are 4 bytes of brightness and little-endian speed. Wave is 7 bytes with one color. Color cycle and color stack are a 31-byte body filled with `FF`, then brightness and color slots, then speed at bytes 29 and 30. More than 7 colors is rejected before that body. Cycle then writes the count at `E5`. Stack writes the count at `E6` and the direction at `EB`. A zone of 4 or more is rejected before any byte. Resize clamps the addressable size to 1 through 60 and does not send enable. The resize minimum comes from the octal macro `01`. `SetAllModes` and `SetZoneMode` send enable `B2` data `04 C6 EB EA 15` first. The mode packet is length 9, four zone bytes, four `FF` bytes, and the sync byte. `SetZoneMode` leaves the other zone slots at `FF` and sync at 0. `DeviceUpdateMode` writes each present zone and then sets all four modes to the same value with sync 1. Save is `90` data `04 9E EB 00 90` and does not send enable. A failed block does not stop the next block. A failed config read keeps brightness `FF` and speed `1388`, then clears colors and direction. A failed color-count read still keeps brightness and speed from a successful 31-byte body.
- Safety: `probe-evga-ampere` reads PCI sysfs only. It does not read firmware and does not check `I2C` port 1. `set-evga-ampere` and `set-evga-ampere-size` require `--confirm-reversible-write` and exactly one PCI card. `save-evga-ampere` requires `--confirm-persistent-write` and exactly one PCI card. Each command builds the blocks, then refuses the `SMBus` write. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `EVGAAmpereGPUController` tree including detector.

## PhilipsHueController

- Rust package: `openrustygb-driver-philips-hue`
- Devices: one `REGISTER_DETECTOR` named Philips Hue. `findBridges` is commented out, so an empty settings list detects nothing. Only saved bridge 0 is considered. Its IP and MAC are copied into the finder. A saved username is added when the key exists, including an empty string. A saved client key is added the same way. A thrown bridge call registers nothing and does not save. When the call succeeds, a missing username, a changed username, a missing client key, or a changed client key sets the save flag. A changed client key is the only case that stores entertainment true. A missing client key, or a username change while the key still matches, stores entertainment false and overwrites a previous true. The save also stores autoconnect false. IP and MAC are left as they were. After that optional save, entertainment and autoconnect are read back. The autoconnect block that would open a stream is commented out, so the flag is not used. Entertainment true registers groups whose type is exactly `Entertainment`, in bridge order, and does not register lights. Entertainment false registers lights with color control and does not register groups. Other group types are skipped. Extra saved bridges are ignored. An entertainment controller is named with an empty manufacturer, so the name starts with a space, its version and serial are empty, and detection leaves it in Disconnected. A light is named `manufacturer model`. Both locations are `IP: ` plus the bridge IP. The zone and every LED are named RGB Light. An entertainment zone stays a single zone whose minimum and maximum equal the light count.
- Behavior: The plain light has Direct only. `DeviceUpdateMode` sends nothing. `SetColor` uses transition 0, not the library default 4. Black is sent only while the dark flag is clear, and the flag then becomes true even if the transfer fails. Any other color clears the flag before the send. A light with no color strategy calls `setColorRGB` and sends no `PUT`. Otherwise the body is the vendored CIE conversion clipped to the light gamut, brightness `round(brightness * 254)` clamped from 0 to 254, and `transitiontime` 0. A missing `on` value is treated as false for the turn-on check and true for the turn-off check, so a bright color adds `on` true and black adds `on` false. Trim drops `xy` when the stored mode is `xy` and the pair matches within `1e-4`, and drops `bri` or `on` when they already match. A body that has only `transitiontime` is not sent. Entertainment `SetColor` sends nothing unless the stream is already connected. The datagram is `HueStream`, version `01 00`, sequence 0, color space 0, then 9 bytes per light: type 0, the low 16 bits of the light id, and each channel stored twice. A color count other than the light count is rejected before any byte is built. A disconnected update sends nothing. Direct sends the datagram. Mode 1 still counts as a timer refresh and sends nothing. The keepalive resends only when Direct has been idle for more than 5000 ms. This crate does not sleep and does not start the thread. Switching to Direct forces every other entertainment controller that is already in Direct back to Disconnected, then connects this one. The constructor and `connect` each `PUT` `stream.active` true. An empty client key throws before either `PUT`. `connect` opens UDP port 2100 only when its own start call returns JSON true. OpenRGB still marks the controller connected when that call returns false. Stop succeeds only when the reply value is JSON false. A TLS write error stops. Each write request uses the original datagram length, including after a short write. A zero-length success would not advance the native loop; this crate attempts it once and stops. A failed stream `PUT` does not stop the second start. The client key is parsed as hex into the PSK, and `strtol` stops a byte at the first invalid digit. The TLS hostname is `localhost`.
- Safety: `probe-philips-hue` does not call `findBridges`, does not read a bridge, and does not open HTTP or UDP port 2100. `set-philips-hue` requires `--confirm-reversible-write`. It builds the light `PUT` for gamut A, B, C, or the maximum gamut with dark clear and no stored state, then refuses the network. `set-philips-hue-entertainment` requires `--confirm-reversible-write`. It builds the `HueStream` datagram, then refuses the network. There is no save command. No socket was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `PhilipsHueController` tree, including the entertainment controller, the settings handler, and the detector.

## AsusTUFLaptopController

- Rust package: `openrustygb-driver-asus-tuf-laptop`
- Devices: two `REGISTER_DETECTOR` entries, both named ASUS TUF Laptop. Linux detects when `access(F_OK)` is zero on `/sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight/kbd_rgb_mode`. Any non-zero result, including a missing file, is absent. The name is ASUS TUF Laptop Keyboard, the vendor is ASUS, and the description is Asus TUF Device. The zone is Keyboard Backlight zone and the LED is Keyboard Backlight LED. Windows queries `Win32_ComputerSystemProduct`. Status `0` fails. Every other status, including a negative status, continues. The result must contain exactly one name, and that name must contain `TUF Gaming`. The match is case-sensitive. `CoInitializeEx` fails only when the code is negative and is not `0x80010106`. That changed-mode code still continues. `checkWMIType` returns 0 when setup enumeration fails. The enumerator must be exactly `ACPI`. The instance id is uppercased. The first hit wins. A substring `ACPI\ATK0100` returns type 1 and does not create a controller. The exact id `ACPI\PNP0C14\ATK` returns type 2. An extra suffix does not. A lowercase enumerator is skipped. Only type 2 calls `CreateFile` on `\\.\ATKACPI`. `INVALID_HANDLE_VALUE` does not return a controller. A null handle is accepted there, and later ioctl calls skip `DeviceIoControl`. The Windows description is WMI Device.
- Behavior: Linux modes are Direct `4`, Static `0`, Breathing `1`, Spectrum Cycle `2`, and Flashing `0A`. Brightness runs from 0 to 3 and defaults to 3. Breathing and spectrum cycle have speed 0 to 2 and default to 1. Direct is rewritten to mode 0 with save 0, and its speed is forced to 0. Every other mode writes save 1. Speed is copied only when the wire mode is 1 or 2. Static and flashing write speed 0. The mode body is `save mode red green blue speed` with no newline. The brightness body is the decimal brightness with no newline. Brightness is not clamped. Spectrum cycle has no color flag, and the update still writes `colors[0]`. The header says save is absent, and there is no `DeviceSaveMode`. A failed mode write still attempts the brightness write. An unknown Linux mode returns before either string is built. Windows modes are Static `00`, Breathing `01`, Color Cycle `02`, and Strobing `0A`. There is no Direct mode. Every mode has brightness 0 to 3, default 3, and manual save. Breathing and color cycle have speed 1 to 3 and default to 2. The header says save is absent. `DeviceSaveMode` and the manual-save flag are present. `DeviceUpdateLEDs` calls `setMode` with save false and does not write brightness. `DeviceUpdateMode` writes brightness and then `setMode` with save false. `DeviceSaveMode` calls `setMode` with save true and does not write brightness. Speed `1` becomes `E1`, speed `3` becomes `F5`, and every other byte, including `2` and `EB`, becomes `EB`. A mode without the speed flag passes `EB` into that switch. The high dword is `magic | (mode << 8) | (red << 16) | (green << 24)`. The low dword is `blue | (speed << 8)`. Runtime magic is `B3`. Save magic is `B4`. The brightness argument is `80 | (brightness & 7F)`. The comment says this form persistently sets brightness. The mask is seven bits. `FF` stays `FF`, and `80` stays `80`. A failed brightness read stays 0. A short status read becomes 0. The extended status destination is not cleared: only the returned prefix is replaced, and three little-endian dwords are then read. `deviceControl` accepts a result only when the handle is non-null and not invalid, the ioctl succeeds, at least 4 bytes come back, and that dword is 1. A short output is forced to 0 and rejected. Power state starts at `BD`. Boot, awake, sleep, shutdown, and save OR in `030000`, `0C0000`, `300000`, `C00000`, and `0100`. The RGB controller does not call it. Fan modes are 0, 1, and 2. The integer is not validated, so a negative mode is passed through. Throttle id `00120075` is declared and never written. The ioctl code is `22240C`. `DEVS` is `53564544`. `DSTS` is `53545344`. A failed ioctl does not stop the next ioctl.
- Safety: `probe-asus-tuf-laptop` checks whether the Linux mode file exists. It does not write that file or the brightness file, and it does not open `ATKACPI`. `set-asus-tuf-linux-direct` requires `--confirm-reversible-write` and the mode file. It builds save 0, then refuses the sysfs write. `set-asus-tuf-linux-mode` requires `--confirm-persistent-write`, rejects Direct, and requires the mode file. It builds save 1, then refuses the sysfs write. `set-asus-tuf-wmi` requires `--confirm-reversible-write` and builds magic `B3`. `set-asus-tuf-wmi-mode` requires `--confirm-persistent-write` because the brightness write is persistent, and it builds that buffer before magic `B3`. `save-asus-tuf-wmi` requires `--confirm-persistent-write` and builds magic `B4`. `set-asus-tuf-wmi-power` requires `--confirm-reversible-write` and leaves the save bit clear. `save-asus-tuf-wmi-power` requires `--confirm-persistent-write` and sets the save bit. `set-asus-tuf-wmi-fan` requires `--confirm-reversible-write`. The Windows commands build the ioctl buffer, then refuse to open `ATKACPI`. No sysfs file was written and no device was opened during validation.
- Verification: 5/5 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `AsusTUFLaptopController` tree, including the Linux and Windows detectors.

## SapphireGPUController

- Rust package: `openrustygb-driver-sapphire-gpu`
- Devices: 32 `REGISTER_I2C_PCI_DETECTOR` rows. The vendor is always `AMD` `1002`. V1 uses address `55`. V3 uses address `28`. The subsystem vendor is Sapphire `1DA2` except the first row, the RX 470/480 Nitro+, which uses the legacy subsystem vendor `174B` with device `67DF` and subsystem device `E347`. The last row is the RX 9070 XT Pure, device `7550` and subsystem device `3490`, on V3. Duplicate names keep distinct 4-tuples: two RX 570/580/590 Nitro+ rows (`E366` and `E399`), three RX 5700 XT Nitro+ rows, and two RX 6900 XT Toxic rows. The RX 9060 XT Pure and Nitro+ rows share device `7590` and differ by subsystem device `493E` and `E493`. NVIDIA `10DE` does not match. The 32 `(device, subvendor, subdevice)` tuples are unique. Identity rejects an `AMD` card before the receive-byte when the bus name does not start with `AMD ADL`, `AMDGPU DM i2c OEM bus`, or `AMDGPU i2c bit bus OEM 0x97`. The prefix match is case-sensitive. A zero or positive receive-byte passes. A negative receive-byte fails. A non-`AMD` vendor skips the bus-name check, and the PCI matcher still requires `AMD`.
- Behavior: V1 modes are Sapphire Blue `00`, Rainbow Wave `01`, PCB Temperature `02`, Fan Speed `03`, Static custom `04` with per-LED and brightness flags, and Off `05` with flags 0. An unknown V1 mode byte selects index 0, the same result as Sapphire Blue. The misspelled brightness macros store minimum 2 and maximum 0. Modes that have the brightness flag use that pair, and the default is the maximum, which is 0. Off leaves the brightness fields at 0. `DeviceUpdateMode` still writes the mode register `00` and then the brightness register `01`, including Off. Brightness is not clamped, so the minimum is greater than the maximum. Color writes are red, green, and blue at `03`, `04`, and `05`. V3 UI modes are Static custom `06`, Rainbow Wave `00` with speed 10 through 250, Runway `01` with speed 5 through 50, Spectrum Cycle `02` with speed minimum 30 and maximum 1, Serial `03` with speed minimum 255 and maximum 5, External Control `FF`, and Off `07`. Sapphire Blue `04` and audio `05` are defined and are not UI modes. `v3_mode_writes` returns a mode error for those values before any byte is built. Speed is not clamped. V3 does not write a brightness register from a mode update. Custom writes external `0F = 0` and then mode `10 = 06`. Rainbow writes external 0, speed `15`, and mode `00`. Runway writes external 0, speed `11`, and mode `01`. A runway mode update does not write the repeat register `12`. Spectrum cycle writes external 0, speed `13`, and mode `02`. Serial writes external 0, speed `16`, and mode `03`. External Control writes only `0F = 1` and does not write the mode register. Off writes external 0, then color `00 00 00`, then mode `07`. Any non-zero external-control read, including a failed read of `-1`, selects External Control at index 5 and ignores the mode byte. Mode `07` with external 0 is index 6. Custom `06` and every unregistered mode byte, including `04` and `05`, select index 0. A V3 color read swaps green and blue: the stored color is red, blue-register, green-register. A V3 color write does not swap: `1A` is red, `1B` is green, and `1C` is blue. The zone is GPU Zone and the LED is GPU LED. There is no save command. A failed byte write does not stop the next byte.
- Safety: `probe-sapphire-gpu` reads PCI sysfs only. It does not receive-byte the card and does not apply the `AMD` bus-name check. `set-sapphire-v1-mode`, `set-sapphire-v1-color`, `set-sapphire-v3-mode`, and `set-sapphire-v3-color` require `--confirm-reversible-write`. Each command requires exactly one Sapphire PCI candidate, and that row's protocol must match the command. They build the byte list, then refuse the `SMBus` write. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `SapphireGPUController` tree, including both Nitro Glow versions and the detector.

## TForceXtreemController

- Rust package: `openrustygb-driver-tforce-xtreem`
- Devices: one `REGISTER_I2C_DRAM_DETECTOR` for JEDEC `046E` and DDR4. The SMBus PCI id must pass `IF_DRAM_SMBUS`. Vendor `0` and `FFFF/FFFF` do not match. Address `77` is the remap controller and is not a module address. The 13 module addresses are `70` through `76`, `78`, and `39` through `3D`. A negative receive-byte falls through to a byte read at command `00`. Either result must be zero or positive before registers `90` through `A0` are checked. Each of those registers must equal `register - 80`. A mismatch stops the scan. Remap starts one slot before the SPD index, skips an address whose quick write is zero or positive, and uses the first address whose quick write is negative. The remap writes are slot index at `E0F8` and the address shifted left by one at `E0F9`, both on `77`. A missing controller at `77` stops the remaining slots. A negative SPD index is not remapped.
- Behavior: The strip is folded. Even LED indexes count up from 0 and odd indexes count down from 14. Each color is stored red, blue, green. Direct updates send 15 blocks of 3 bytes at `E100` and do not apply. Effect updates use `E300` and then apply `E02F = 01`. One effect LED applies. One direct LED does not. The zone LED values stay 0, so a zone update writes LED 0 from `colors[0]` fifteen times. Direct mode writes only the direct register `1` and apply. Other modes write mode, speed, and direction, apply, then clear the direct register and apply again. Random breathing, chase, and chase fade use wire modes `06`, `0A`, and `08`. Left is wire reverse `1`. Right is wire forward `0`. Modes without the direction flag write direction `0`. Modes without the speed flag write speed `0`. Speed is not clamped, and the UI minimum `04` is slower than the maximum `00`. A non-zero direct register forces UI Direct. Spectrum-cycle chase reads back as Chase with random color. Forward reads back as right. Every other direction byte reads back as left. LED labels are `DRAM LED 0` through `DRAM LED 14`. The header marks save, and there is no `DeviceSaveMode`. A failed transfer does not stop the next transfer.
- Safety: `probe-tforce-xtreem` reads PCI sysfs only. It does not test address `77`, read SPD, scan the 13 addresses, or send remap writes. `set-tforce-xtreem-direct`, `set-tforce-xtreem-effect`, and `set-tforce-xtreem-mode` require `--confirm-reversible-write`, one DRAM SMBus candidate, and one of the 13 module addresses. Direct and effect need 15 colors. They build the transfers, then refuse the `SMBus` write. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `TForceXtreemController` tree including detector.

## GigabyteRGBFusion2BlackwellGPUController

- Rust package: `openrustygb-driver-gigabyte-rgb-fusion2-blackwell-gpu`
- Devices: 27 `REGISTER_I2C_PCI_DETECTOR` rows at address `75`. The subsystem vendor is Gigabyte `1458`. NVIDIA rows use `10DE`. AMD rows use `1002`. The first row is the RTX 5060 Ti Gaming OC (`2D04` / `4191`, single zone). The last row is the RX 9070 XT GAMING (`7550` / `2431`, gaming layout). The two RTX 5090 XTREME WATERFORCE rows share that name and differ by subsystem device `4171` and `4172`. No two rows share a PCI 4-tuple. An AMD card is rejected before the identity write unless the bus name starts with `AMD ADL`, `AMDGPU DM i2c OEM bus`, or `AMDGPU i2c bit bus OEM 0x97`. NVIDIA does not check the bus name. Identity writes 64 bytes starting `10 01` and ignores the write result, then reads 4 bytes. The read passes when byte 0 is `01`, byte 1 is `01` or `02`, and byte 2 is `01`. Byte 3 is ignored. A negative read fails. A short read treats missing bytes as `00`.
- Behavior: Each lighting block is 64 bytes. Direct uses register `16`. Every other mode uses `12`. Pulse forces brightness `0A`. The 5090 D layout rewrites Direct to Static before that choice, so it uses `12`. A zero color count stores the first color into the zone slot and uses it as the header. A positive count does not update the slot, so the header stays at the previous color. Slots start black here; native leaves them uninitialized. Payload colors start at byte 12, or byte 11 on the 5080 master and 5090 D layouts. More than 8 colors, an empty color list, or a zone of 6 or more is rejected before any byte is built. Direction is not written. `DeviceUpdateLEDs` sends one packet for a single-zone card, six for gaming, three for waterforce, four for AORUS waterforce, and six for both master layouts. Gaming zones 4 and 5 and waterforce zone 2 use the last LED. AORUS waterforce skips hardware zone 0. Master zone 5 is sent again as UI zone 4. `numberOfColors` is not cleared between zones. Color Shift and Dazzle start with 8 mode colors. Claws does not resize its color vector. Dazzle is registered on waterforce and is absent on single-zone and AORUS waterforce cards. Wave is absent on the single-zone layout. Tricolor `09` is not a mode. Pulse has no brightness flag, and `SetZone` still forces the maximum. Save is `13 01` followed by zeros and does not repeat the colors. A failed block does not stop the next block.
- Safety: `probe-gigabyte-fusion2-blackwell` reads PCI sysfs only. It does not write the identity block, does not read the 4-byte reply, and does not apply the AMD bus-name check. `set-gigabyte-fusion2-blackwell` and `set-gigabyte-fusion2-blackwell-all` require `--confirm-reversible-write` and one PCI card. `save-gigabyte-fusion2-blackwell` requires `--confirm-persistent-write` and one PCI card. Each command builds the blocks, then refuses the raw `I2C` transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GigabyteRGBFusion2BlackwellGPUController` tree including detector.

## GalaxGPUController

- Rust package: `openrustygb-driver-galax-gpu`
- Devices: nine `REGISTER_I2C_PCI_DETECTOR` rows. Vendor and subsystem vendor are both NVIDIA `10DE`. The first eight rows use address `23`: KFA2 RTX 2070 EX (`1F02` / `12FE`) through GALAX RTX 3080 SG (`2206` / `1455`). The last row is the GALAX RTX 5070 Ti EX Gamer 1-Click OC (`2C05` / `205C`) at address `51`. No two rows share a PCI 4-tuple. A Zotac card with device `2206` does not match because its subsystem vendor is not NVIDIA. Identity stores `i2c_smbus_read_byte_data` in an `unsigned char`, so a negative result becomes `FF` and fails. Address `23` passes when register `00` is `27` or `30` and does not read `01`. Address `32` is accepted by the test and is not used by any row. It passes when register `00` is `26` or `27` and register `01` is `10` or `20`. Any other first byte skips the second read. Address `51` passes when register `00` is `80`. Other addresses read nothing. v1 calls `RegisterRGBController` and returns an empty vector. v2 returns the controller.
- Behavior: v1 Direct has value 1 and writes static registers `05=00` and `06=01`. Breathing writes `04` and `00`. Rainbow writes `84` and `02`. Cycle Breathing writes `84` and `40`. Any other value writes nothing. Reading the static pair selects UI index 1, breathing selects 2, rainbow selects 3, and cycle breathing selects 4, which is past the four-mode list. No match keeps the current index. `GetActiveMode() == 1` calls the direct color function. Both color functions write red, green, and blue at `02`, `03`, and `04`. An empty list writes nothing. The color command requires one color and rejects any other count before a byte is built. There is no v1 save. v2 Direct writes sync `00`, mode `01`, the speed byte at both `21` and `22`, and brightness at `2D`. Its speed range stays 0/0 while the speed flag is set. Breathing writes mode `02`. Rainbow writes `16`. External Sync sets sync `01` and leaves the mode at static `01`. Off writes mode `19`. An unknown v2 value uses that static default and still writes speed and brightness. Speed and brightness are not clamped. A sync byte of `01` forces UI index 3 even when the mode register is Off. Save writes the mode packet and then `40=5A`. It does not write a color. The header comment says save is absent. `DeviceSaveMode` and the manual-save flag are present. The `direct` field starts false and the updates do not read it. The zone and LED are both named GPU.
- Safety: `probe-galax-gpu` reads PCI sysfs only. It does not read registers `00` or `01`, so the controller is not confirmed. `set-galax-v1`, `set-galax-v2-mode`, and `set-galax-v2-color` require `--confirm-reversible-write` and one PCI card of that protocol. `save-galax-v2` requires `--confirm-persistent-write` and one v2 card. Each command builds the byte list, then refuses the `SMBus` transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GalaxGPUController` tree, including both protocol versions and the detector.

## ZotacV2GPUController

- Rust package: `openrustygb-driver-zotac-v2-gpu`
- Devices: 16 `REGISTER_I2C_PCI_DETECTOR` rows. Vendor is NVIDIA `10DE` and the subsystem vendor is ZOTAC `19DA`. Address is `49` on every row. The first row is the RTX 3070 AMP Holo LHR (`2488` / `8617`). The last row is the RTX 4090 AMP Extreme AIRO (`2684` / `4675`). The two RTX 4080 AMP Extreme AIRO rows share that name and differ by subsystem device `1688` and `2688`. No two rows share a PCI 4-tuple. Identity is a raw `I2C` read whose result is zero or positive. The bytes from that read are ignored. A non-zero address then writes `A0 F1` and seven trailing zeros and reads the version as the bytes before the first NUL. Address 0 skips that read. Twelve version strings select the zone map. Unknown text, including a trailing space or a different case, is not registered. The UI still creates one zone named GPU Zone and one LED named GPU LED.
- Behavior: `N653A-1013` and `N696E-1040` have one zone. `N653E-1013`, `N612E-1011`, and `N612A-1012` have two. `N617E-1011` has three. `N618E-1013` and `N618A-1015` have four and an external strip. `N675E-1019` and `N675E-1062` have one zone and an external strip. `N675A-1019` and `N675A-1062` have five zones and an external strip. The synchronized zone is one past the last real zone, and an external strip counts as a real zone. The with-external index is the one after that, and it is not what the UI writes. Flash is registered only when there is more than one zone. Shine and Dance are not modes. `DeviceUpdateMode` sends three 21-byte blocks: turn on at zone 0, then the same config for idle and active at the synchronized zone with sync `01`. Static, breath, wink, random, slide, marquee, and drip carry one color. Duet carries two and stores preset 4 unless the pair is one of the four presets, in which case the last match wins. Fade, flash, rainbow, and path send black. A mode name containing `(circuit)` writes circuit `00`. Its twin writes `01`. Other modes write `00`. Right is wire `01`. Every other direction is `00`. A short color list is rejected before any block is built. `GetMode` writes `A0 F0`, discards the first read, and parses a second read. A non-zero reset byte still matches when the zone and idle match. There is no separate save command. The mode blocks are the automatic save. A failed block does not stop the later blocks.
- Safety: `probe-zotac-v2` reads PCI sysfs only. It does not read address `49` and does not write the version block, so the zone count is not chosen. `set-zotac-v2` requires `--confirm-persistent-write`, a known controller version, and one PCI card. It builds the three blocks, then refuses the raw `I2C` transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ZotacV2GPUController` tree including detector.

## HyperXDRAMController

- Rust package: `openrustygb-driver-hyperx-dram`
- Devices: one `REGISTER_I2C_DRAM_DETECTOR` for JEDEC `0117` and DDR4. The SMBus PCI id must pass `IF_DRAM_SMBUS`. Vendor `0` and `FFFF/FFFF` do not match. Address `27` must accept a receive-byte whose result is zero or positive. Every SPD slot sets a bit at its index. An index of 8 or more does not stick in the mask, and it still updates the Fury or Predator flag. Manufacturer byte `06` equal to `01` is Fury. Any other value is Predator. All Fury slots are named HyperX Fury RGB. All Predator slots are named HyperX Predator RGB. A mix stays HyperX DRAM. An empty mask does not register. A negative receive-byte ignores the slots. The native detector sleeps 1 ms per slot. This crate does not sleep. Bits `n` and `n + 4` enable the same logical slot, so mask `11` is one slot and five LEDs. Four logical slots are 20 LEDs. Zones are `HyperX Slot {n}` and LEDs are `HyperX Slot {zone}, LED {led}`, both 1-based. The vendor is HyperX and the description is HyperX DRAM Device.
- Behavior: The active-slot walk is `0`, `2`, `1`, `3`. Slot bases are `11`, `41`, `71`, and `A1`. Brightness is always `64`. `SetLEDColor` opens with apply `01` and does not send `02` or `03`. A slot of 4 or more, or an LED of 5 or more, is rejected before any byte is built. A flat LED past the active count still resolves to mapped slot 3. Direct LED updates write one color packet per LED and then one closing apply. The direct command requires one color per active LED and rejects a short list before any byte is built. An empty direct list with no active slot is only the closing apply. `SetAllColors` in direct mode writes `E5 = 21` once per active slot. Static mode always writes custom `E4 = 09` and ignores the random flag. Rainbow always writes random `E3 = 05` plus the timer. Spectrum cycle always writes random `E3 = 04` plus on-time and change-time. Heartbeat writes off-time, on-time, and fixed delay `03 E8`. Its UI speeds are the comet speeds, so the maximum is `0064` rather than the unused heartbeat-fast constant `01F4`. Blink writes the speed as off-time and fixed on-time `07 D4`. An unknown mode writes only apply `01`, `02`, and `03`. Speed is not clamped. A specific-color mode update appends the effect color after the mode packet. Random and none do not. A non-direct single-LED update applies inside the effect packet and then applies again. An empty effect color is rejected before any byte is built. There is no save command. A failed byte write does not stop the next byte.
- Safety: `probe-hyperx-dram` reads PCI sysfs only. It does not receive-byte address `27` and does not read SPD, so the Fury or Predator name is not chosen. `set-hyperx-dram` and `set-hyperx-dram-mode` require `--confirm-reversible-write` and one DRAM SMBus candidate. The mode packet does not use the slot mask. They build the byte list, then refuse the `SMBus` transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `HyperXDRAMController` tree including detector.

## PatriotViperController

- Rust package: `openrustygb-driver-patriot-viper`
- Devices: one `REGISTER_I2C_DRAM_DETECTOR` for JEDEC `8501` and DDR4. The SMBus PCI id must pass `IF_DRAM_SMBUS`. Vendor `0` and `FFFF/FFFF` do not match. Address `77` must accept a quick write with a zero or positive result. Each SPD slot at `50` through `57` sets a bit when manufacturer bytes `00` through `07` are `MICSYS_D`. A negative quick write does not inspect slots. An empty mask does not register. LED count is five times the number of set bits in the low eight bits. Slot count counts only the low four bits. The RGB controller still creates one linear zone of five LEDs named Patriot Viper RGB LED 1 through 5.
- Behavior: Every controller register call writes `(register, first)` and then `(third, second)`. A color call is ordered red, blue, green, so the second register is the green byte and its value is blue. Direct LED updates from the RGB controller write effect registers `3B` through `3F` and do not apply. The slot overload ignores the slot and writes direct registers `30` through `34`, then apply `35=01`. Effect LED updates repeat the start frame, static preamble, one effect color, and the mode tail for each of the five LEDs. `SetDirect` writes the start frame, static preamble, and mode `07`. `SetMode` uses the fixed speed table unless that entry is `-1`. Random color mode writes a dark reset first. Dark and Raindrop commit immediately. The other modes would start the keepalive thread; this crate returns the first step and its delay and does not wait. Wire Direct is absent from the step tables, so `SetMode` treats it as speed 0 and a keepalive mode. `GetDelay` returns 7000 ms at the end of Viper, 1000 ms and 590 ms on Viper sub-steps 4 and 5, and 0 ms at the end of Heartbeat and Marquee. There is no save command. A failed byte write does not stop the next byte.
- Safety: `probe-patriot-viper` reads PCI sysfs only. It does not quick-write `77` and does not read SPD. Direct, effect, and mode commands require `--confirm-reversible-write` and one DRAM SMBus candidate. They build the byte list, then refuse the `SMBus` transfer. No bus was opened and the keepalive thread was not started during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `PatriotViperController` tree including detector.

## GigabyteRGBFusion2SMBusController

- Rust package: `openrustygb-driver-gigabyte-rgb-fusion2-smbus`
- Devices: one `REGISTER_I2C_DETECTOR`. The DMI manufacturer must be exactly `Gigabyte Technology Co., Ltd.` and the board name must be one of the 21 built-in names. The `SMBus` PCI id must pass `IF_MOBO_SMBUS`, including vendor `0` and `FFFF/FFFF`. The subsystem vendor must be Gigabyte `1458`. A bus name containing `dmdc` is skipped before the quick write. Address `68` then needs a quick write whose result is zero or positive. There are 10 slots: CPU, `???`, Motherboard Logo, Case Rear, Case, `???`, `???`, ARGB Header 1, ARGB Header 2, and `???`. The crate matches the built-in list and does not write the settings document.
- Behavior: Each slot is 16 bytes. Color is stored blue, green, then red. Brightness starts at `64` and is replaced only for Color Cycle, Digital Wave, and Digital D, F, and G. Pulse writes both timers as `20 * speed` and `03 * speed`, truncated to a byte. Digital B stores `05 - speed / 60` with unsigned wrap. Digital E uses divisor 50. Flashing writes fixed timers and stores the low speed byte as the flash count. Static does not clear timers left by an earlier effect. A pair is written as 32 bytes at `20`, `22`, `24`, `26`, or `28`. Updating either slot in a pair sends both. Apply is word `01FF` at register `17`. An empty color list still applies. More than 10 colors is rejected. Slot 10 is rejected. `DeviceUpdateMode` writes nothing. `GetDeviceMode` returns 0. There is no save command. A failed block write does not stop the apply word.
- Safety: `probe-gigabyte-fusion2-smbus` reads DMI and PCI sysfs only. It does not read `I2C` adapter names, so `dmdc` is not checked, and it does not quick-write address `68`. Zone and all-zone commands require `--confirm-reversible-write`, a listed board, and one PCI candidate. They build the block and the apply word, then refuse the `SMBus` transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GigabyteRGBFusion2SMBusController` tree including detector.

## GainwardGPUController

- Rust package: `openrustygb-driver-gainward-gpu`
- Devices: 14 `REGISTER_I2C_PCI_DETECTOR` rows. Address `08` is protocol v1: GTX 1080 Phoenix and GTX 1080 Ti Phoenix. Address `49` is protocol v2 for the other twelve cards. The first row is the GTX 1080 Phoenix (`10DE:1B80` / `10B0:1B80`). The last row is the RTX 4080 Phantom GS (`10DE:2704` / `10B0:F297`). No two rows share a PCI 4-tuple. v1 identity is a quick write with value `0`. The `s32` result is stored in a `bool`, so `0` does not register and any other result does. v2 reads register `00` and then `E0`. The data value must be `0`. The mode value must be less than `5`. A failed mode read is `-1`, which still passes that comparison. A failed data read still reads the mode register. Other addresses do not touch the bus.
- Behavior: v1 writes red, green, and blue at `03`, `04`, and `05`, then `06=FF`. An empty color list writes nothing. `SetMode` and `DeviceUpdateMode` write nothing. `GetDeviceMode` returns `1`, but the constructor does not call it and leaves the active mode at `0`. v2 direct LED updates write the primary color at `6C` and then mode `E0=00`, control `60=01`, and speed `E2=02`. A static mode update writes those three registers with the mode speed and does not write a color. Breathing splits the speed into low and high bytes and writes `62`, `64`, `63`, then `65`. It writes the primary and secondary colors and sets control `60=22` with speed `02`. Rainbow writes cycle mode `01`, software control, the low speed byte, and direction `E1`. Strobe writes the tertiary color at `E4` and then falls through into that same mode and direction sequence with strobe mode `02`. A color-bank value other than secondary or tertiary uses the primary registers. There is no save command. Failed byte writes do not stop the later bytes.
- Safety: `probe-gainward-gpu` reads PCI sysfs only. It does not send the v1 quick write and does not read `00` or `E0`. `set-gainward-v1` requires `--confirm-reversible-write` and one v1 PCI card. `set-gainward-v2` and `set-gainward-v2-mode` require `--confirm-reversible-write` and one v2 PCI card. Each command builds the byte list, then refuses the `SMBus` transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GainwardGPUController` tree, including both protocol versions and the detector.

## GigabyteRGBFusion2GPUController

- Rust package: `openrustygb-driver-gigabyte-rgb-fusion2-gpu`
- Devices: 92 `REGISTER_I2C_PCI_DETECTOR` rows. Subsystem vendor is Gigabyte `1458`. Vendors are NVIDIA `10DE` and AMD `1002`. Addresses are not all the same. `10DE:2489` / `1458:405A` is registered twice: RTX 3060 Ti GAMING OC LHR Rev 2 at `32`, then the same PCI ID at `62`. Both rows stay in the table. An AMD GPU whose bus name does not start with `AMD ADL`, `AMDGPU DM i2c OEM bus`, or `AMDGPU i2c bit bus OEM 0x97` fails identity before any write. Other buses write `AB 00 00 00 00 00 00 00` and then read four bytes. The read must start with `AB`. A failed write still reads. A failed read fails the probe. There are five zones, `GPU zone 1` through `GPU zone 5`.
- Behavior: Direct, Flash, Double Flash, Wave, and Gradient send a mode block at `88` and a color block. Zones 0 and 1 use color register `B0` and include both stored colors. Zone 2 uses `B1`. Zones 3 and 4 use `40` and do not store zone 4. The stored colors start black here; native leaves them uninitialized. Pulse forces brightness `63`. Color Cycle sends only the mode block. Gradient uses mystery `08`. Color Shift uses the mode-color count as the mystery byte and then four banks at `B0 + zone * 4`. Tricolor uses mystery `08` and the same banks. Both bank layouts read eight color slots. Slots the caller does not provide are black. Native Tricolor leaves the unused slots uninitialized. An unknown mode sends nothing. Save is `AA` followed by seven zero bytes. Color Cycle has no manual-save flag. The other modes do. A failed block write does not stop the later blocks.
- Safety: `probe-gigabyte-fusion2-gpu` reads PCI sysfs only. It does not write the `AB` block and does not read a reply. `set-gigabyte-fusion2-gpu` requires `--confirm-reversible-write`, one PCI card, and an address that matches one row for that card. `save-gigabyte-fusion2-gpu` requires `--confirm-persistent-write` and the same address check. Both build the blocks, then refuse the raw `I2C` transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GigabyteRGBFusion2GPUController` tree including detector.

## ZotacBlackwellGPUController

- Rust package: `openrustygb-driver-zotac-blackwell-gpu`
- Devices: two `REGISTER_I2C_PCI_DETECTOR` rows at `SMBus` address `4B`. Both are NVIDIA `10DE` and ZOTAC subsystem vendor `19DA`. The RTX 5080 AMP Extreme INFINITY is `2C02/1762` with zones Logo, Side Bar, and Infinity Mirror. The RTX 5090 SOLID OC is `2B85/1761` with zones ZOTAC Gaming and Logo. An unknown device and sub-device pair falls back to Zone 0, Zone 1, and Zone 2. Identity is a byte read of register `10`. Any successful byte passes, including `00` and `FF`. A failed read does not read the version. The version is a 32-byte block at `F0`, stopped at the first zero, with trailing `FF` and spaces removed. A non-printable byte or an empty result becomes `Unknown`.
- Behavior: Each zone update writes `20` through `2F` and then commit `17=01`. Register `20` is `00`. `21` is the zone index. `22` is the mode. Color A is `23` through `25` and color B is `26` through `28`. Brightness, speed, and direction are `29`, `2A`, and `2B`. `2C` through `2F` stay `00`. Per-LED modes write that zone's color and black as color B. Fade and Prism write both colors black. A mode-specific list uses the first color and the second only when two colors are present. Direction right is `01`. Every other direction value is `00`. Brightness and speed are not clamped to 100. `DeviceUpdateMode` repeats the stage and commit once per zone. A per-LED update with the wrong color count builds nothing. A failed byte write does not stop the commit. Native waits 3 ms between bytes and 10 ms after commit. There is no separate save command. Every mode has automatic save. Reload register `11` is never written.
- Safety: `probe-zotac-blackwell` reads PCI sysfs only. It does not read register `10` or the version block. `set-zotac-blackwell` and `set-zotac-blackwell-all` require `--confirm-persistent-write` and one PCI candidate. They build the staged bytes and the commit, then refuse the `SMBus` transfer. No bus was opened during validation.
- Verification: 4/4 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ZotacBlackwellGPUController` tree including detector.

## EVGATuringGPUController

- Rust package: `openrustygb-driver-evga-turing-gpu`
- Devices: 26 `REGISTER_I2C_PCI_DETECTOR` rows. Every row is NVIDIA `10DE`, subsystem vendor EVGA `3842`, and `SMBus` address `49`. The first row is the EVGA GeForce RTX 2070 XC Black (`10DE:1F02` / `3842:2071`). The last row is the EVGA GeForce RTX 2080 Ti FTW3 Ultra Hydro Copper (`10DE:1E07` / `3842:2489`). No two rows share a PCI 4-tuple. The detector registers only when the GPU `I2C` port is 1. There is no identity read.
- Behavior: Unlock is `0E` written as `E5`, `E9`, `F5`, then `F9`. Lock is `08=01`, then `0E=F0`, then `0E=E0`. `SetColor` and `SetMode`, including an unknown mode, wrap the body in unlock and lock. Direct LED updates write color A at `6C` and black color B at `70`, and both brightness bytes use the mode brightness. Static `SetMode` writes wire mode `01` and color A only. Rainbow writes wire mode `0F`, brightness at `6F`, and `19=11`. Breathing and Flashing both write wire mode `22`. Their speed is the UI value times 10, split little-endian. Flashing writes the transition words as 0. Breathing writes those words as the same scaled speed. On-times use the scaled speed for both modes. The speed write order is `74`, `75`, `64`, `65`, `68`, `69`, `62`, `63`, `66`, `67`, then `61=01`, `6A=00`, and `6B=00`. A mode-color list whose length is not 2 sends black as color B. Save is seven writes and repeats `0E=E0`. It does not write `08=01` and does not resend the mode. A failed byte write does not stop the later bytes. `GetMode` reads `60` again when the first byte is `FF`. Wire `22` with a zero B-to-A word is Flashing. Brightness and speed are not clamped. Off has no mode flags. Breathing and Flashing store brightness fields without `HAS_BRIGHTNESS`. Their speed minimum is slower than the maximum.
- Safety: `probe-evga-turing` reads PCI sysfs only. It does not check port 1 and does not read a register. `set-evga-turing` and `set-evga-turing-mode` require `--confirm-reversible-write` and one PCI candidate. `save-evga-turing` requires `--confirm-persistent-write`. Each command builds the byte list, then refuses the `SMBus` transfer. No bus was opened during validation.
- Verification: 5/5 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `EVGATuringGPUController` tree including detector.

## CrucialController

- Rust package: `openrustygb-driver-crucial`
- Devices: one `REGISTER_I2C_DETECTOR` for Crucial Ballistix DRAM. The SMBus PCI id must pass `IF_DRAM_SMBUS`. Vendor `0` and `FFFF/FFFF` do not match. The eight probe addresses are `39`, `3A`, `3B`, `3C`, `20`, `21`, `22`, and `23`. A receive-byte must succeed, then commands `A0` through `AF` must read `00` through `0F`. The loop finishes even after a mismatch. A Micron name at register `1025`, or else at `1030`, is required. The name compare stops at the first zero byte. The detector can remap modules through address `27` before those probes. A failed read of `27` stops the remaining slots. A free address is written as slot, `address << 1`, and `F0`.
- Behavior: Register selection is a word write at command `00` with the address bytes swapped. Direct lighting writes red at `8300`, green at `8340`, and blue at `8380`. A failed block write falls back to command `01` and does not stop the later channels. Effect colors write eight registers per LED. The LED mask is `1 << index`. Red, green, and blue are `82ED`, `82EE`, and `82EF`. A direct LED update sends only the blocks. A static LED update sends effect colors and then mode `CF`. Switching to Direct sends mode `CF` first and then the effect colors. `SetMode` always uses speed `10`. There is no save command. Brightness writes exist in the controller and are not used by the RGB updates.
- Safety: `probe-crucial` reads PCI sysfs only. It does not read DIMM addresses and does not write address `27`. `set-crucial` and `set-crucial-mode` require `--confirm-reversible-write`, one DRAM SMBus candidate, and one of the eight addresses. They build the register list, then refuse the SMBus transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CrucialController` tree including detector.

## NVIDIAIlluminationController

- Rust package: `openrustygb-driver-nvidia-illumination`
- The December NVIDIA Illumination V1 table contains 39 PCI rows with
  vendor `10DE`. Fifteen set `TREATS_RGBW_AS_RGB` and 24 keep a white channel.
- Behavior: Each `setZone` zeroes the control block, sets version `72012` and `bDefault` clear, calls get, edits that zone, then calls set. A failed get still calls set. The native accessor waits 30 ms after each call. Off and Direct both set manual mode `0`. Off writes zeros. Direct RGB stores the color and the brightness byte without clamping it to 100. RGBW cards that keep a white channel zero RGB and store the integer average of the min and max channels when those channels differ by 10 or less. Cards that treat RGBW as RGB leave white at 0. Single-color and fixed zones store brightness 0 when red, green, and blue are all 0. Any other mode still gets and sets, and does not edit the zone. Zone 32 or above is rejected before either call. There is no save command.
- Safety: `probe-nvidia-illumination` reads PCI sysfs only and does not initialize NVAPI. `set-nvidia-illumination` requires `--confirm-reversible-write`, one PCI candidate, and a zone type, because the type normally comes from the get call. It builds the zone fields, then refuses the NVAPI call. No GPU was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `NVIDIAIlluminationController` tree including detector.

## HPOmenLaptopController

- Rust package: `openrustygb-driver-hp-omen-laptop`
- Devices: one `REGISTER_DETECTOR` for the Omen 4-zone laptop keyboard. It is a Windows `WMI` device at `ROOT\WMI`, class `hpqBIntM`, method `hpqBIOSInt128`, instance `ACPI\PNP0C14\0_0`. Every call carries the sign `SECU`. Lighting support is command `131081` type `1`, and byte 0 bit 0 must be set. The keyboard type is command `131080` type `43`, and the type value is that byte plus one. Only without-numpad (`3`, raw byte `2`) is registered. A failed or unsupported lighting query does not ask for the keyboard type. The zone is linear, `leds_min` is 0, and `leds_max` is 4. The LEDs are Keyboard WASD, Keyboard Left, Keyboard Middle, and Keyboard Right.
- Behavior: `setColors` queries command `131081` type `2`, writes four zones in reverse order at offset 25, and sends the whole buffer back as type `3`. A list that is not four colors does not query. A failed query or a buffer shorter than 37 bytes does not write. Off sends type `5` bytes `100 00 00 00`. Direct sends `228 00 00 00`. Any other mode sends nothing. There is no save command.
- Safety: `probe-hp-omen-laptop` does not open `WMI`, so lighting support and keyboard type are not queried. Color and mode commands require `--confirm-reversible-write`. The color command builds the reversed triples and the query header, then refuses the `WMI` call. No BIOS command was sent during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `HPOmenLaptopController` tree including detector.

## GigabyteRGBFusionController

- Rust package: `openrustygb-driver-gigabyte-rgb-fusion`
- Devices: one `REGISTER_I2C_DETECTOR` for RGB Fusion 1.0 at address `0x28`. The SMBus PCI id must pass `IF_MOBO_SMBUS`, which includes vendor `0`, `FFFF/FFFF`, AMD FCH `1022:790B`, and the listed Intel SMBus devices. The subsystem vendor must be Gigabyte `1458`. Identity is a quick write, then byte `F2` must be `C4`. A failed quick write does not read `F2`. Two zones are always created: Motherboard and RGB Header.
- Behavior: The constructor switches to bank 0 and writes `02=09`. `SetLEDColor` switches to bank 1, writes that channel's RGB and commit byte (`03=01` or `0B=01`), switches back to bank 0, reads the mode register, and writes it back plus `0x10`. LED indexes other than 0 and 1 write nothing. `SetAllColors` uses one bank-1 switch for both channels, then writes both mode registers back. `SetMode` writes both channels' mode bytes as `mode + 0x10` and the speed-table timers. Speed `0` is `01E0` and `4000`, speed `1` is `00F0` and `2000`, and speed `2` is `0078` and `1000`. Direct's speed field stays 0, so a Direct mode update uses the slow timers. A speed above 2 is rejected before any write. A failed read returns `-1` from this tree's SMBus wrapper, so the write-back byte is `0F`. A failed write does not stop the remaining bytes. `GetDeviceMode` compares the raw register with the unoffset values `00`, `01`, and `02`. Register `0` selects Direct because it is listed first. There is no save command. `dump` is not exposed.
- Safety: `probe-gigabyte-fusion` reads PCI sysfs only and does not quick-write or read `F2`. Color and mode commands require `--confirm-reversible-write` and one PCI candidate. The color command takes the raw mode byte that a read would have returned, builds the byte-data list, and does not perform that read. Both commands then refuse the SMBus transfer. No bus was opened during validation.
- Verification: 4/4 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GigabyteRGBFusionController` tree including detector.

## GigabyteSuperIORGBController

- Rust package: `openrustygb-driver-gigabyte-superio-rgb`
- Devices: one `REGISTER_DETECTOR` for Gigabyte RGB. The DMI manufacturer must be exactly `Gigabyte Technology Co., Ltd.` and the board name must contain `X570 UD`. The only accepted chip id is `ITE8688`: `(id & 0xFFF8) == 0x8688`, so `0x8688` through `0x868F` match and `0x8687` does not. The other chip names in the native comment are not in the switch. When the manufacturer matches, native enters Super I/O at `0x2E` and then `0x4E` before it tests the board name.
- Behavior: Entry writes `87` twice, then `01=00`, `55=00`, `55=00`, and `07=00`. Exit writes `02=01`. Color writes `B3 B4 B5` and again `C3 C4 C5`, wrapped by entry and exit. Direct and Static both write mode `00`: `B0=0F`, `B1=00`, `B2=20`, `C0=0F`, `C1=00`, `C2=10`. Rainbow writes eight values, including `B0` twice (`00` then `7F`) and `C0` twice (`00` then `7F`). Breathing uses `8F` and flashing uses `0F` with `B1=08`. A mode outside `00` through `03` writes nothing. A failed index write skips that register's data byte and the next register is still attempted. There is no save command. An empty color list does not write.
- Safety: `probe-gigabyte-superio` reads DMI sysfs only and does not enter Super I/O. Color and mode commands require `--confirm-reversible-write`, an explicit `2e` or `4e` port, and a matching DMI board. They build the port sequence, then refuse the Super I/O write. No port was opened during validation.
- Verification: 4/4 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GigabyteSuperIORGBController` tree including detector.

## AsusAuraGPUController

- Rust package: `openrustygb-driver-asus-aura-gpu`
- Devices: 74 `REGISTER_I2C_PCI_DETECTOR` rows. 57 are NVIDIA `10DE` and 17 are AMD `1002`. Every row uses ASUS subsystem vendor `1043`. The `SMBus` address is `0x29` or `0x2A`. The detector does not filter the GPU port. No two rows share a PCI 4-tuple.
- Behavior: Registers are `SMBus` byte-data. Color writes red `04`, green `05`, and blue `06`. An empty color list writes nothing. Extra colors each get their own trio. Off writes black and then static mode `01`. Direct and Static both write mode `01`. Breathing is `02`, flashing `03`, and spectrum cycle `04`. The sync register `0C` is never written. `SaveOnlyApplies` returns false for Vega 64 Strix subsystem `04C4` and for every other subsystem, so a color or mode update does not write apply register `0E`. `DeviceSaveMode` writes only `0E` = `01`. A failed write does not stop the remaining bytes. Identity reads `20` and `21` and accepts `(high << 8) + low == 1589`. An AMD bus whose name does not start with `AMD ADL`, `AMDGPU DM i2c OEM bus`, or `AMDGPU i2c bit bus OEM 0x97` fails before those reads. A static mode register is reported as Direct only when the direct flag is set.
- Safety: `probe-asus-aura-gpu` reads PCI sysfs only and does not read `20` or `21`. Color and mode commands require `--confirm-reversible-write`. `save-asus-aura-gpu` requires `--confirm-persistent-write`. Each command needs one PCI row, builds the byte-data list, then refuses the `SMBus` transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `AsusAuraGPUController` tree including detector.

## GigabyteRGBFusionGPUController

- Rust package: `openrustygb-driver-gigabyte-rgb-fusion-gpu`
- Devices: 85 `REGISTER_I2C_PCI_DETECTOR` rows. NVIDIA vendor `10DE`, Gigabyte subsystem vendor `1458`. The `SMBus` address is per row (`0x32`, `0x47`, `0x48`, `0x55`, `0x62`, `0x63`, or `0x71`). The detector does not filter the GPU port. GTX 1050 Ti G1 Gaming is registered twice for `10DE:1C82` / `1458:372A`, at `0x47` and `0x48`. RTX 2070 SUPER Gaming OC 3X is registered twice for `10DE:1E84` / `1458:4008`, at `0x47` and `0x55`. The first row wins when a caller asks for one match. A write refuses when more than one row matches the same PCI ids.
- Behavior: Transfers are `SMBus` send-byte and receive-byte, not byte-data. `SetColor` sends `40`, red, green, blue. `SetMode` sends `88`, mode, speed, brightness. `Save` sends `AA` and three `00` bytes. Address `0x62` appends four more `00` bytes to every command. Direct uses static mode `01`. Breathing is `02`, flashing `04`, dual flashing `08`, and spectrum cycle `11`. Color Cycle's stored value is `0x10 | MODE_FLAG_HAS_BRIGHTNESS | MODE_FLAG_MANUAL_SAVE` = `0x110`. The `unsigned char` cast sends low byte `10`; the manual-save bit in `0x100` is dropped, and the brightness flag does not change that low byte. Color Cycle's flag field is only `MODE_FLAG_HAS_SPEED`, and its brightness fields stay 0. Speed and brightness are not clamped. A failed send does not stop the remaining bytes of that command. An empty or multi-color list does not write. Identity writes `AB` then three `00` bytes (eight bytes total at `0x62`) and stops if that first send fails. It then reads four bytes. The first must be `AB` and the second must be `10`, `11`, `12`, or `14`, except address `0x48`, which passes after those reads anyway.
- Safety: `probe-gigabyte-fusion-gpu` reads PCI sysfs only and does not send `AB`. `set-gigabyte-fusion-gpu` and `set-gigabyte-fusion-gpu-mode` require `--confirm-reversible-write`. `save-gigabyte-fusion-gpu` requires `--confirm-persistent-write` and builds `SetMode` followed by `Save`. Each write needs one PCI row, builds the send-byte list, then refuses the `SMBus` transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GigabyteRGBFusionGPUController` tree including detector.

## PNYARGBEpicXGPUController

- Rust package: `openrustygb-driver-pny-argb-epic-x-gpu`
- Devices: six `REGISTER_I2C_PCI_DETECTOR` rows for RTX 5060 Ti, 5070, 5070 Ti, 5070 Ti OC, 5080, and 5090 ARGB Epic-X cards. NVIDIA vendor `10DE`, PNY subsystem vendor `196E`, I2C address `0x60`. The detector accepts only GPU port 1. The 5080 and 5090 are the large variant. Small cards have 41 LEDs. Large cards have 44, including a rear logo. Explosion and Supernova stay commented out and do not match.
- Behavior: Every update is a 7-byte I2C block. Zone mode is mode, brightness, speed, subcommand, then RGB. Direct LED writes are mode `09`, brightness `FF`, the LED index, `00`, then RGB. Logo LEDs use the front register at indexes 20 through 23. Front LEDs use indexes 0 through 19. Arrow uses register `02`. The large rear logo uses register `0F`. A Direct update first writes the zone preamble, then one packet per LED. Off, cycle, neon, infinity, streamer, and wave write the zone packets only. Cycle's speed metadata runs from `0F` down to `00`. The other effects run from `5F` down to `00`. The controller does not clamp the speed byte. There is no save command.
- Safety: `probe-pny-argb-epic-x` reads PCI sysfs only. Direct, off, and the effect commands require `--confirm-reversible-write` and one PCI candidate, build the blocks, then refuse the I2C write. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `PNYARGBEpicXGPUController` tree including detector.

## SeagateController

- Rust package: `openrustygb-driver-seagate`
- Devices: one detector, Seagate FireCuda HDD. The SCSI vendor must begin with `Seagate` and the product must begin with `FireCuda HDD`. Six LEDs are in one linear strip. The UI names are Direct, Flashing, Breathing, and Spectrum Cycle. Direct uses static mode `01`.
- Behavior: Each LED is one SCSI write. The 12-byte CDB starts `D2` then ASCII `SetLed`, byte 9 is `30`, and byte 10 is the payload length. Sense data is 32 bytes. Static is 14 bytes, flashing 16, breathing 20, and spectrum 10. Save sets byte 8 to `03` for static, flashing, and breathing. Spectrum always writes `02 B4` and ignores the save flag. A short color list writes nothing. A failed write does not stop the remaining LEDs.
- Safety: `probe-seagate` reads `/sys/class/scsi_generic` vendor and model files only and does not open `/dev/sg`. `set-seagate` requires `--confirm-reversible-write`. `save-seagate` requires `--confirm-persistent-write`. Each command needs one matching drive and six colors, builds the `SetLed` commands, then refuses the SCSI write. No device was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `SeagateController` tree including detector.

## GigabyteRGBFusion2DRAMController

- Rust package: `openrustygb-driver-gigabyte-rgb-fusion2-dram`
- Devices: one `REGISTER_I2C_DETECTOR` for RGB Fusion 2 DRAM at address `0x67`. The SMBus PCI id must pass `IF_DRAM_SMBUS`: AMD FCH `1022:790B` or one of the listed Intel SMBus devices. Vendor `0` and `FFFF/FFFF` do not match. Identity is a quick write, then byte `E1` = `01`, word `ED` = `3282`, and word `EB` = `0800`. A failed quick write does not write `E1`. A word `ED` other than `3282` does not read `EB`. The enable write is still attempted when that write fails.
- Behavior: Six LEDs share a 32-byte buffer written as an SMBus block at `0x20`, then apply byte `0x28` = `0F`. Direct enables one LED with `1 << index`, stores Pulse `02`, and sets bytes 16, 22, 29, and 30 to `01`, `02`, `01`, `01`. The first Direct LED sends 32 bytes. Later Direct LEDs send the first 15 bytes. Static, Off, and Flash use mask `3F` and send 32 bytes. Blue, green, and red sit at bytes `0C`, `0D`, and `0E`. Speed is ignored. Brightness is not clamped to the metadata maximum of 100. A non-Direct update leaves the Direct hack bytes in the buffer. A failed block write still attempts the apply byte.
- Safety: `probe-gigabyte-fusion2-dram` reads PCI sysfs only and does not quick-write or read `E1`, `ED`, or `EB`. Direct, static, and off require `--confirm-reversible-write` and one PCI candidate, build the buffer, then refuse the SMBus transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GigabyteRGBFusion2DRAMController` tree including detector.

## EVGAGP102GPUController

- Rust package: `openrustygb-driver-evga-gp102-gpu`
- Devices: eight `REGISTER_I2C_PCI_DETECTOR` rows for GTX 1070 FTW2 Gaming, GTX 1080 FTW2 Gaming, 11G, and DT, plus GTX 1080 Ti SC2 Gaming, FTW3, FTW3 Hybrid, and K|NGP|N. NVIDIA vendor `10DE`, EVGA subsystem vendor `3842`. The registered I2C address is `00` and is ignored. The detector accepts only GPU I2C port 1. Zones are Nameplate `4A` (colors `09 0A 0B`, ready `03`, clear `00`), Kingpin Backplate `2A` (colors `30 31 32`, ready `E9`, clear `E0`), and FTW3 Backplate `4F` (colors `30 31 32`, ready `03`, clear `00`). A zone is kept when register `04` reads `1F` or `91` within three attempts.
- Behavior: Direct writes command `E5`, then `E9`, at register `0E`. RGB is written only when that register then reads the zone ready byte. The end command is `E0`. A completion value other than the clear byte does not cancel the write. Off is mode `00` and Direct is `01`, one write to register `0C`, with no command sequence. Any other mode byte selects Off's index. `DeviceUpdateSingleLED` updates every zone. The controller location string stays empty because it is copied before zones exist. `SaveSettings` sends nothing.
- Safety: `probe-evga-gp102` reads PCI sysfs only and does not read register `04`. `set-evga-gp102` and `set-evga-gp102-mode` require `--confirm-reversible-write`, one PCI candidate, and one zone key, build the command sequence, then refuse the SMBus transfer because this command does not open a bus. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `EVGAGP102GPUController` tree including detector.

## ManliGPUController

- Rust package: `openrustygb-driver-manli-gpu`
- Devices: one `REGISTER_I2C_PCI_DETECTOR` for MANLI GeForce RTX 4090 Gallardo. NVIDIA `10DE:2684`, subsystem vendor `10DE`, subsystem device `167C`, I2C address `0x49`. The detector does not filter the GPU port. A raw 8-byte query `A0 F1 00 00 00 00 00 00` must be followed by a reply whose C string is `N675M-1018`. Any other version has zero zones and is not registered. Address `0` skips the version read.
- Behavior: A mode update is one 30-byte SMBus block at register `A0`. Byte 0 is on. Static, breathing, wave, strobing, and rainbow store the mode at byte 6, RGB at bytes 7 through 9, speed at 10, and brightness at 11. Missing colors become black, and only the first color is used. Color cycle ignores RGB, writes breathing mode `01`, and sets byte 13 to `07`. Speed and brightness are not clamped to the metadata maximum of 100. Off is 30 zero bytes. The device saves each update.
- Safety: `probe-manli-gpu` reads PCI sysfs only and does not send the firmware query. `set-manli-gpu` and `set-manli-gpu-off` require `--confirm-persistent-write` and one PCI candidate, build the block, then refuse the transfer because this command does not open I2C. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ManliGPUController` tree including detector.

## ColorfulTuringGPUController

- Rust package: `openrustygb-driver-colorful-turing-gpu`
- Devices: two `REGISTER_I2C_PCI_DETECTOR` rows, both named iGame GeForce RTX 2070 SUPER Advanced OC-V. NVIDIA vendor `10DE`, device `1E84`, Colorful subsystem vendor `7377`, subsystem devices `1401` and `140A`. I2C address `0x50`. The detector accepts only GPU I2C port 1.
- Behavior: Each update is one raw I2C write. The checksum starts at 1, adds the body, keeps the low byte, and stores 256 minus that byte. Direct is `08 00 20 10` plus RGB. Direct save is `88 02 32 02` plus RGB. State Display is `08 01 32 04` plus RGB. Breathing is `88 01 32 02` plus RGB. Off is `85 00 00 0A`. Spectrum Cycle is `85 04 32 02`. A 27-byte raw read parses the mode from bytes 2 through 4 and the color from bytes 5 through 7. An unknown mode selects index 0. Only Direct save uses the save header.
- Safety: `probe-colorful-turing` reads PCI sysfs only. Live color, off, spectrum, breathing, and state display require `--confirm-reversible-write`. Direct save requires `--confirm-persistent-write`. Each command builds the packet, then refuses the I2C write because this command does not open a bus. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ColorfulTuringGPUController` tree including detector.

## EVGASMBusController

- Rust package: `openrustygb-driver-evga-acx30-smbus`
- Devices: one `REGISTER_I2C_DETECTOR` for EVGA ACX 30 motherboards. The SMBus PCI id must pass `IF_MOBO_SMBUS`: vendor `0`, the `FFFF/FFFF` pair, AMD FCH `1022:790B`, or one of the listed Intel SMBus devices. Subsystem vendor must be EVGA `3842`. The controller address is `0x28`. Identity is a quick write, then register `01` greater than 0 with bit 0 set. A failed quick write does not read that register.
- Behavior: Unlock writes control `0E` = `E5`, then `E9`, and reads `0E`. Lock writes `E0` and reads `0E`. Color is red `09`, green `0A`, blue `0B` inside unlock and lock. Off writes `21` = `E7` and `22` = `CE`. Every other mode writes `21` = `E5` and `22` = `E7`, then the mode byte at `0C`. Speed is written to `19` for every mode, including Off. A mode update then writes each zone color. Modes are Off `00`, Static `01`, Spectrum Cycle `02`, and Breathing `05`. Speed runs from 0 to 255 with default 4. The device saves each update. The zone and LED are both named Motherboard.
- Safety: `probe-evga-acx30` reads PCI sysfs only and does not quick-write or read register `01`. `set-evga-acx30-color` and `set-evga-acx30` require `--confirm-persistent-write` and one PCI candidate, build the register sequence, then refuse the transfer because this command does not open SMBus. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `EVGASMBusController` tree including detector.

## PNYGPUController

- Rust package: `openrustygb-driver-pny-gpu`
- Devices: 44 `REGISTER_I2C_PCI_DETECTOR` rows for PNY XLR8, Palit, and NVIDIA reference cards. NVIDIA vendor `10DE`, I2C address `0x49`. The detector accepts only GPU I2C port 1. PNY subsystem vendor is `196E`. Palit rows use `1569` or NVIDIA `10DE`.
- Behavior: Off writes control `E0` = 0 and mode `60` = 0. Direct then writes red `6C`, blue `6E`, green `6D`, and brightness `6F`. Brightness is not clamped; the mode default is 255 while the metadata maximum is 100. Cycle writes `E0` = 1, `E1` = 0, `E2` = speed, `E3` = `1F`. Strobe writes nine bytes from `E0` = 2 through fade `E8` = 5, with red, green, then blue. Native `GetMode` reads register `00`, not `60`. There is no save command.
- Safety: `probe-pny-gpu` reads PCI sysfs only. Direct, off, cycle, and strobe require `--confirm-reversible-write`, one PCI candidate, then refuse the SMBus byte writes because this command does not open a bus. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `PNYGPUController` tree including detector.

## MSIRGBController

- Rust package: `openrustygb-driver-msi-rgb`
- Devices: one detector, `MSI-RGB`. Manufacturer must be `Micro-Star International Co., Ltd.`, that string without the final period, or `MSI`. The board name must contain one of 50 ids; the earliest id in the native table wins. Invert follows that row (`7B89` inverts, `7A40` and `7D95` do not). SuperIO addresses are `0x2E` and `0x4E`. The device id masked with `FFF8` must equal NCT6795 `D350` or NCT6797 `D450`. Both addresses can match.
- Behavior: The constructor selects logical device `09`, clears bit 3 and sets bit 4 of register `2C`, selects logical device `12`, writes enable `E0` only when those bits are clear, then writes `E4` = 0, `FF` = `E2` or `FE` when inverted, and `FD` = 0. Direct keeps the high nibble of each channel and duplicates it across `F0` through `F3`, `F4` through `F7`, and `F8` through `FB`. The zone is one LED named `MSI LED`. Native `SetMode` has no function body. There is no save command.
- Safety: `probe-msi-rgb` reads DMI sysfs only and does not enter SuperIO. `set-msi-rgb` requires `--confirm-reversible-write`, address `2E` or `4E`, and one color, builds the Direct registers, then refuses the transfer because this command does not enter SuperIO. No port was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `MSIRGBController` tree including detector.

## PNYLovelaceGPUController

- Rust package: `openrustygb-driver-pny-lovelace-gpu`
- Devices: twelve `REGISTER_I2C_PCI_DETECTOR` rows for RTX 4070 Ti, 4070 Ti Super, 4080, 4080 SUPER, and 4090 XLR8 cards. NVIDIA vendor `10DE`, PNY subsystem vendor `196E`, I2C address `0x60`. The detector accepts only GPU I2C port 1.
- Behavior: Every update is a 7-byte SMBus block at register `0x02`. Off is seven zero bytes. Direct is mode `06`, brightness `FF`, the LED index, then RGB, sent once per fan, right, and left LED. Cycle, wave, and flash invert speed from `B2`, `BF`, and `4D`. Breath inverts speed from `19`.
- Safety: `probe-pny-lovelace` reads PCI sysfs only. Direct and effect commands require `--confirm-reversible-write`, then refuse the SMBus block because this command does not open a bus. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `PNYLovelaceGPUController` tree including detector.

## PatriotViperSteelController

- Rust package: `openrustygb-driver-patriot-viper-steel`
- Devices: one `REGISTER_I2C_DRAM_DETECTOR` for JEDEC `FF7E` and SPD DDR4 type 12. The controller address is `0x77`. A stick is accepted when that address answers a quick write and an SPD slot's manufacturer bytes are `50 44 41 31 00 00 00 00`.
- Behavior: Direct is five LEDs at registers `17` through `1B`. Each LED is two SMBus byte writes. The first stores red at the LED register. The second uses green as the register and blue as the value. There is no save command.
- Safety: `probe-patriot-viper-steel` prints the detector and does not open a bus. `set-patriot-viper-steel` requires `--confirm-reversible-write` and five colors, builds the ten writes, then refuses the SMBus transfer. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `PatriotViperSteelController` tree including detector.

## ZotacTuringGPUController

- Rust package: `openrustygb-driver-zotac-turing-gpu`
- Devices: four `REGISTER_I2C_PCI_DETECTOR` rows for RTX 2070 SUPER Twin Fan, RTX 2080 SUPER Twin Fan, RTX 2080 AMP, and RTX 2080 Ti AMP. NVIDIA vendor `10DE`, ZOTAC subsystem vendor `19DA`, I2C address `0x49`. The enable probe writes `A0 F1 01 00 00 00 00 00`.
- Behavior: A mode update is one raw 8-byte write: register `A0`, zone `00`, mode, red, green, blue, `00`, speed. Static is `00`, flashing `01`, wave `02`, breathing `03`, spectrum cycle `04`. Speed slowest is `09`, normal `04`, fastest `00`. Native then reads the controller back; skipping that read can hang the device. There is no separate save command.
- Safety: `probe-zotac-turing` reads PCI sysfs only and does not send the enable packet. `set-zotac-turing` requires `--confirm-reversible-write`, one PCI candidate, one mode, a speed from 0 to 255, and one color, then refuses the I2C write. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ZotacTuringGPUController` tree including detector.

## EVGAPascalGPUController

- Rust package: `openrustygb-driver-evga-pascal-gpu`
- Devices: five `REGISTER_I2C_PCI_DETECTOR` rows for GTX 1070 FTW DT Gaming, FTW, FTW Hybrid, 1070 Ti FTW2, and 1080 FTW. NVIDIA vendor `10DE`, EVGA subsystem vendor `3842`, I2C address `0x49`. The detector accepts only GPU I2C port 1.
- Behavior: Color writes red `09`, green `0A`, and blue `0B`. Modes are Off `00`, Direct `01`, Rainbow `02`, and Breathing `05` at register `0C`. Save writes `23` = `E5` and stores onboard settings.
- Safety: `probe-evga-pascal` reads PCI sysfs only. Color and mode require `--confirm-reversible-write`. Save requires `--confirm-persistent-write`. Each command refuses the SMBus transfer because it does not open a bus. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `EVGAPascalGPUController` tree including detector.

## CorsairVengeanceController

- Rust package: `openrustygb-driver-corsair-vengeance`
- Devices: one `REGISTER_I2C_DRAM_DETECTOR` for JEDEC `021D` and SPD DDR4 type 12. Each SPD slot is probed at `address + 8` and `address - 0x40 + 8`. Identity is a quick write followed by `BA` at registers `A0` through `AF`.
- Behavior: Static color is five SMBus byte writes: fade time `A4` = 0, red `B0`, green `B1`, blue `B2`, mode `A6` = 0. Native `SetMode` ignores Fade and Pulse and always writes mode 0.
- Safety: `probe-corsair-vengeance` prints the detector and does not open a bus. `set-corsair-vengeance` requires `--confirm-reversible-write`, one hex address, and one color, then refuses the SMBus write because this command does not open a bus. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CorsairVengeanceController` tree including detector.

## ColorfulGPUController

- Rust package: `openrustygb-driver-colorful-gpu`
- Devices: 37 `REGISTER_I2C_PCI_DETECTOR` rows. NVIDIA vendor `10DE`, Colorful subsystem vendor `7377`, I2C address `0x61`. The handshake write is `AA EF 81 02 1C 02` and a reply is accepted only when its first three bytes are `AA EF 81`.
- Behavior: Direct is one raw I2C write. Vulcan subsystem `1200` and Neptune subsystem `1301` use the 122-byte packet (`AA EF 01 04 88 26` then 38 RGB triples and a little-endian sum). Every other card uses the 11-byte packet (`AA EF 12 03 01 FF` then RGB and the same checksum).
- Safety: `probe-colorful-gpu` reads PCI sysfs only. `set-colorful-gpu` requires `--confirm-reversible-write`, one PCI candidate, and one color, then refuses the I2C write because this command does not open a bus. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ColorfulGPUController` tree including detector.

## PalitGPUController

- Rust package: `openrustygb-driver-palit-gpu`
- Devices include 69 PCI registrations. V1 uses address `0x08` and the
  `PALIT` identity at register `0x07` on port 1. V2 uses address `0x49`.
- V1 sends RGB and `0xFF` in one block at `0x03`. The V2 plan programs
  RGB, static mode, software control and speed in six ordered byte writes.
- Safety: `probe-palit-gpu` reads PCI sysfs only. `set-palit-gpu` requires `--confirm-reversible-write`, one PCI candidate, and one color, then refuses the SMBus write because this command does not open an I2C bus. No bus was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `PalitGPUController` tree including detector.

## QMKController

- Rust package: `openrustygb-driver-qmk`
- Devices: 258 Keychron `REGISTER_HID_DETECTOR_IPU` rows, VID `3434`, interface 1, usage `FF60:61`, plus Vial `PU` Raspberry Pi 500+ `2E8A:0011` and YMDK 84 `20A0:422D` usage `FF60:61`. Extra Vial and OpenRGB boards stay settings matchers and are not static detectors.
- Behavior: Direct is HID output plus a timed read. Keychron and Vial reports are 33 bytes with HSV triples, nine LEDs per packet, then a 1000 ms read. OpenRGB protocol versions `0x09/0x0B/0x0C/0x0D/0x0E` are packet builders selected by the protocol byte.
- Safety: `probe-qmk` enumerates static detectors only. `set-qmk` requires `--confirm-reversible-write` and one unambiguous static endpoint. No device was opened during validation.
- Verification: 8/8 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `QMKController` tree including three detectors.

## DebugController

- Rust package: `openrustygb-driver-debug`
- Devices: settings-backed virtual controllers from key `DebugDevices`. `devices[]` are preset types (motherboard/dram/gpu/keyboard/mouse/argb) with zone flags `single`/`linear`/`keyboard`/`underglow`/`resizable`. `CustomDevices[]` require `DeviceName`, `DeviceType`, `DeviceDescription`, `DeviceLocation`, `DeviceVersion`, `DeviceSerial`, and `DeviceZones`; incomplete entries are skipped.
- Behavior: Direct is in-memory. Native `DeviceUpdateLEDs` is empty, so apply only validates LED count. Custom matrix maps keep the native `matrix_width`=rows / `matrix_height`=columns swap. Default keyboard layout uses 106 keys (FULL main+fn+extras+numpad).
- Safety: `probe-debug` parses settings JSON only. `set-debug` requires `--confirm-reversible-write` and exactly one configured device. No hardware was opened during validation.
- Verification: 8/8 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `DebugController` tree including detector.

## CreativeController

- Rust package: `openrustygb-driver-creative-xg6`
- Devices: SoundBlasterX G6 HID `041E:3256` interface 4; SoundBlaster AE-5 Windows HD-Audio PCI `1102:0012` (`REGISTER_DETECTOR`, not HID).
- Behavior: G6 Direct is three 64-byte HID output reports. AE-5 Direct is a 1044-byte `AE5_LED_Command` IOCTL payload: internal APA102 command `0x03` sent twice (RGB + alpha `FF`), then optional external WS2812 command `0x02` (BRG + alpha `00`) for LEDs past the five internal ones.
- Safety: `probe-creative-xg6` enumerates HID only. `probe-creative-ae5` enumerates PCI `1102:0012` only and does not open HD-Audio. Both `set-creative-xg6` and `set-creative-ae5` require `--confirm-reversible-write`. AE-5 writes use Windows IOCTL `0x77772400` and are refused on this host. No device was opened during validation.
- Verification: 5/5 driver tests, strict Clippy, and the app guard tests.
- Deleted native files: the `CreativeController` tree including G6 and AE-5 detectors.

## GigabyteRGBFusion2USBController

- Rust package: `openrustygb-driver-gigabyte-rgb-fusion2-usb`
- Devices: ITE VID `048D` PIDs `8297/8950/5702/5711` and GC-USB VID `0414` PID `A100`. Five `REGISTER_HID_DETECTOR_PU` lines, usage `FF89:CC`.
- Behavior: Direct is 64-byte HID feature reports, report id `0xCC`. Motherboard Direct is `SetLEDEffect(-1, EFFECT_STATIC)` then `ApplyEffect` (`0x28`). IT5711 zone mask is `0x07FF`; GC-USB forces led `-1`. ARGB strips remap headers onto `0x58/0x59/0x62/0x63` and send 19 LEDs per `PktRGB` with calibration byte order. Builtin strip effects are disabled with `CC 32` before Direct strip writes.
- Safety: `probe-gigabyte-fusion2-usb` enumerates only. `set-gigabyte-fusion2-usb` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 11/11 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `GigabyteRGBFusion2USBController` tree including detector.

## SinowealthController

- Devices: VID `258A`. Glorious O/D and Everest `FF00`; ZET Fury Pro IPU iface 1 `FF00:1`; GMOW wireless `FFFF`; Xenon 200 `FF00:1` excluding iface 1; Thor 300 and keyboard `010C` IPU iface 1 `FF00:1`. Commented F11 `0049` and keyboard `0016` do not match. ZET is registered before Xenon so PID `1007` iface 1 is ZET.
- Behavior: Direct is HID feature reports. Glorious/Everest 520-byte RBG Static; ZET 59-byte 7 LEDs; Xenon 154 then 9; GMOW three 65-byte Static frames; Thor 300 107×8 Custom; keyboard `010C` 520-byte `1..=170` RGB.
- Safety: `probe-sinowealth` enumerates only. `set-sinowealth` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 10/10 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `SinowealthController` tree including detector.

## CorsairPeripheralV2Controller

- The 42 V2 registrations use Corsair vendor `1B1C`, interface 1 and usage page `FF42`. This includes the K65 Mini on that page. The legacy K65 interface path excludes this endpoint. Wireless receiver detection is separate from the attached device topology.
- Behavior: Direct is 65-byte HID output reports. Software family uses colour-block RGB planes; hardware uses colour-block when `light_ctrl` is 1 and RGB triplets when `light_ctrl` is `0x22`. Block writes are `BLK_W1`/`BLK_WN`. One-shot CLI uses 65-byte `pkt_sze` and skips constructor `GetAddress` probe reads. Slipstream receivers have no Direct LEDs.
- Safety: `probe-corsair-peripheral-v2` enumerates only. `set-corsair-peripheral-v2` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 13/13 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CorsairPeripheralV2Controller` tree including detector.

## EVisionKeyboardController

- Devices: EVision/Sonix V1 VID `0C45` PIDs `5004/5104/5204/652F/7672/7698/8520` and VID `320F` PIDs `5000/502A/505B/5078/5064/5084`; V2 BYGG `320F:5041`; Endorfy Omnis `3299:0012`. Detector is `REGISTER_HID_DETECTOR_IP` interface 1, usage page `FF1C`.
- Behavior: 64-byte HID output reports, report id `0x04`. V1 Direct is command `0x11` in 54-byte RGB chunks over 126 LEDs with a signed checksum. V2 Direct is command `0x12` in 56-byte chunks over the key map (106 EVision / 104 Endorfy). Logo and edge zones are not Direct.
- Safety: `probe-evision-keyboard` enumerates only. `set-evision-keyboard` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 13/13 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `EVisionKeyboardController` tree including both detectors.

## EVGAUSBController

- Devices: EVGA VID `3842`. Z15 ISO/ANSI `260E/2608` and Z20 ANSI/UK `260A/2610` IPU interface 1 usage `08:4B`. X20 wired/wireless `2420/2402` IPU interface 2 usage `FFFF:0000`. X12 `2422` IPU interface 1 usage `0008:004B`.
- Behavior: Direct is HID feature reports. Keyboards send one 792-byte `06 EA 02 01` frame (108 or 132 LEDs). X20 Static sends three 65-byte per-LED frames. X12 sends one 40-byte static frame for four LEDs. Hardware effects and saves stay unimplemented.
- Safety: `probe-evga-usb` enumerates only. Keyboard, mouse, and X12 writes require `--confirm-reversible-write` and one unambiguous endpoint of that class. No device was opened during validation.
- Verification: 8/8 driver tests, strict Clippy, and the app guard tests.
- Deleted native files: the `EVGAUSBController` tree including keyboard, mouse, and X12 detectors.

## AlienwareKeyboardController

- Devices: Alienware AW410K `04F2:1968` and AW510K `04F2:1830`, IPU interface 2, usage `FF00:0001`, 65-byte HID.
- Behavior: Direct is initialize output, feature `05 01 51 00`, commit output, then `SendDirectOn` feature `0E <count> 00 01` plus 4-key output packets. AW410K is 107 LEDs, AW510K is 106. Padding goes to the next multiple of 4 so every key is sent; native `size % 4` overflow is not reproduced.
- Safety: `probe-alienware-keyboard` enumerates only. `set-alienware-keyboard` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 7/7 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `AlienwareKeyboardController` tree including both detectors.

## CorsairController

- Devices: not a lighting endpoint. Native `CorsairDeviceGuard` is a Windows named mutex `Global\CorsairLinkReadWriteGuardMutex`; non-Windows Acquire/Release is a no-op.
- Behavior: Rust `CorsairDeviceGuard` serializes in-process with `std::sync::Mutex`. It does not open HID/USB/serial devices.
- Safety: no probe/set lighting CLI. Other Corsair lighting families keep their own confirm flags.
- Verification: 2/2 driver tests and strict Clippy.
- Deleted native files: `CorsairDeviceGuard.cpp`, `CorsairDeviceGuard.h`.

## MSIMonitorController

- Devices: MSI MAG gaming monitors HID `1462:3FA4` interface 0 usage `0001:0000`. Optix `FF00:1` is a matcher negative.
- Behavior: Probe is MATCH-only. Direct queries layout via 64-byte `0x01 0xB0`, then sends 78-byte `0x71` (legacy MAG272, 9 LEDs) or 168-byte `0x72` from `LAYOUTS`. Dual-block versions 11/13/15 and bulk versions 31/47 stay unimplemented as native.
- Safety: `probe-msi-monitor` enumerates only. `set-msi-monitor` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 12/12 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `MSIMonitorController` tree including detector.

## MountainKeyboardController

- Devices: Mountain Everest `3282:0001` interface 3 usage `FF00:0001` (151 LEDs, output reports) and Everest 60 ANSI `0005` / ISO `0006` interface 2 usage `FFFF:0001` (147 LEDs, feature reports).
- Behavior: Direct is 65-byte HID. Everest Direct uses OutputWriter; Everest 60 Direct uses FeatureWriter plus FeatureReader acknowledgements. Save is a separate persistent command.
- Safety: `probe-mountain-keyboard` enumerates only. Direct requires `--confirm-reversible-write`; save requires `--confirm-persistent-write`. No device was opened during validation.
- Verification includes checking all Everest 60 LED addresses for duplicates and sending distinct offline test colors to slash (94) and Up Arrow (99).
- Deleted native files: the `MountainKeyboardController` tree including detector.

## RoyuanKeyboardController

- Devices: VID `3151` Akko 3068B Plus `4003` interface 0; Skyloong GK68HE Pro `5029` interface 2; Epomaker TH80 Pro USB `4010` / dongle `4011` interface 2; Attack Shark K86 `4015` interface 2.
- Behavior: 65-byte feature reports. Direct is one color via command `0x0E` (`COMMAND_SET_DIRECT_COLOR`) with ones-complement checksum.
- Safety: `probe-royuan-keyboard` enumerates only. `set-royuan-keyboard` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 5/5 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `RoyuanKeyboardController` tree including detector.

## LEDStripController

- Devices: settings-backed serial LED strips (`LEDStripDevices`). Protocols are Keyboard Visualizer (`AA` + RGB + BE checksum), Adalight (`Ada` + count + XOR), TPM2 (`C9 DA` + size + RGB + `36`). `basic_i2c` is SMBus-only and is not on the serial CLI.
- Behavior: Direct packets are RGB. Default baud is 115200. Empty strips are rejected before open.
- Safety: `probe-led-strip` enumerates serial port names only. `set-led-strip` requires `--confirm-reversible-write`, a serial protocol name, and one enumerated port. No port was opened during validation.
- Verification: 15/15 driver tests, strict Clippy, and the app guard tests.
- Deleted native files: the `LEDStripController` tree including detector.

## CorsairHydroController

- Devices: H100i PRO RGB `1B1C:0C15`, H115i PRO RGB `1B1C:0C13`, H150i PRO RGB `1B1C:0C12`, libusb interface 0, bulk OUT `0x01` IN `0x81`.
- Behavior: Constructor init is two vendor control transfers `0x40/0x00/0xFFFF` and `0x40/0x02/0x0002` (no device reset). Direct is color packet `0x56` with a duplicated single RGB triple, then apply-shift `0x55 0x01`. Firmware query `0xAA` is not required for Direct. Hardware blink/pulse/shift persist and are not on the one-shot CLI.
- Safety: `probe-corsair-hydro` enumerates USB descriptors only. `set-corsair-hydro` requires `--confirm-reversible-write` and one unambiguous device. No device was opened during validation.
- Verification: 12/12 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CorsairHydroController` tree including detector.

## CorsairCommanderCoreController

- Devices: Commander Core/Core2/3/4/5/6 `1B1C:0C1C/0C32/0C1D/0C3C/0C3D/0C3E` and Core XT `1B1C:0C2A`, interface 0, usage `FF42:0001`.
- Behavior: HID reports are 97 (V2), 65 (Core2 V3), 385 (XT), or 1025 (original Core firmware major 1). Direct writes endpoint `0x22 0x00`. Constructor firmware query plus `SetFanMode(false)`. One-shot CLI does not start keepalive and does not send destructor hardware mode `01 03` / `00 01`.
- Safety: `probe-corsair-commander-core` enumerates only. `set-corsair-commander-core` requires `--confirm-reversible-write` and one unambiguous endpoint. No device was opened during validation.
- Verification: 17/17 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CorsairCommanderCoreController` tree including detector.

## NZXTHue2Controller

- Devices: Hue 2 family VID `1E71` including Hue 2, Ambient, motherboard, RGB & Fan Controller, Kraken X3/2024 Elite, Smart Device V2, and RGB Controller PIDs. Native detector is VID/PID only.
- Behavior: 64-byte HID reports. Constructor handshake `10 01`/`11 01` then `20 03`/`21 03`. Direct is GRB groups of 20 plus apply `22 A0`. Channel is 0-based. Hardware effects may persist and are not on the Direct CLI.
- Safety: `probe-nzxt-hue2` enumerates only. `set-nzxt-hue2` requires `--confirm-reversible-write`. No device was opened during validation.
- Verification: 10/10 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `NZXTHue2Controller` tree including detector.

## LightSaltController

- Device: LightSalt peripherals `0483:5750` interface 1 usage `0001:0000`.
- Behavior: 33-byte writes (report id `00` plus 32 payload) and 32-byte timed reads. Keyboard is 84 colors including Color Filter; keypad is 19. Save is `FE F0`.
- Safety: `probe-light-salt` enumerates only. Direct requires `--confirm-reversible-write` plus `keyboard|keypad`. Save requires `--confirm-persistent-write`. No device was opened during validation.
- Verification: 15/15 driver tests, strict Clippy, and the app guard tests.
- Deleted native files: the `LightSaltController` tree including detector.

## AlienwareController

- Devices: Dell G Series `187C:0550` and `187C:0551`. Native detector is VID/PID only.
- Behavior: 34-byte HIDAPI feature reports. Lighting plays unsaved animation slot `0xFFFF` with `FINISH_PLAY`. Flash erase is not exposed.
- Safety: `probe-alienware` enumerates only. `set-alienware` requires `--confirm-reversible-write`. No device was opened during validation.
- Verification: 8/8 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `AlienwareController` tree including detector.

## ClevoKeyboardController

- Devices: ITE 8291 `048D:600B` usage `FF03:0001` and ITE 829x `048D:8910` usage `FF89:00CC`.
- Behavior: 8291 Direct is 8-byte feature plus 65-byte BGR row output for 102 KLM keys. 829x Direct is 6-byte feature reports for 105 keys. Lightbar PID `7001` is a different family.
- Safety: `probe-clevo-keyboard` enumerates only. `set-clevo-keyboard` requires `--confirm-reversible-write`. No device was opened during validation.
- Verification: 12/12 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ClevoKeyboardController` tree including detector.

## ThrustmasterSolController

- Devices: Thrustmaster Sol-R Right/Left `044F:0422/042A` and Sol F16/F18 Right/Left `044F:0420/0421/0428/0429`. Lighting is vendor-class interface 1; interface 0 is joystick HID and is never claimed.
- Behavior: USB interrupt OUT `0x02`, 64-byte packets, marker `0xFF`. Grip reports `01 88` one LED each, base reports `01 08` batched 15. RGB order is R, G, B. Direct is volatile (`0x00`); EEPROM save sets persist `0x80`. Native close only releases the interface.
- Safety: `probe-thrustmaster-sol` enumerates USB descriptors only. `set-thrustmaster-sol` requires `--confirm-reversible-write`, exactly 21 colors, and one unambiguous device. `set-thrustmaster-sol-save` requires `--confirm-persistent-write`. No device was opened during validation.
- Verification: 10/10 driver tests, strict Clippy, and the app guard tests.
- Deleted native files: the `ThrustmasterSolController` tree including detector.

## ValveSteamMachineController

- Device: Linux sysfs `/sys/class/leds/*valve-leds*`. Native sorts by bracket index descending (`[16]` … `[0]`).
- Behavior: Direct writes `multi_intensity` as decimal `R G B`. Hardware effect, `brightness_scale`, and delay live on the first LED after that sort. `manual` is displayed as Direct.
- Safety: `probe-valve-steam-machine` lists matching sysfs directories only. `set-valve-steam-machine` requires `--confirm-reversible-write` and a color count matching discovered LEDs. No sysfs attribute was written during validation.
- Verification: 7/7 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `ValveSteamMachineController` tree including the Linux detector.

## HYTEMousematController

- Device: HYTE CNVS mousemat `3402:0B00` and `3402:0B01`, USB interface 0.
- Behavior: Linux/FreeBSD use libusb bulk OUT `0x01`. Windows/macOS use USB serial ACM at 2_000_000 baud. Direct is a 4-byte firmware-animation-off packet `FF DC 05 00` then a 157-byte stream `FF EE 02 01 00 32 00` plus 50 GRB colors scaled by native `(72 * channel) / 100`. Rainbow firmware animation is not registered; native comments that streaming does not return to firmware animation.
- Safety: `probe-hyte-mousemat` enumerates USB descriptors only. `set-hyte-mousemat` requires `--confirm-reversible-write`, exactly 50 colors, and one unambiguous device. No device was opened during validation.
- Verification: 7/7 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `HYTEMousematController` tree including Linux/FreeBSD libusb and Windows/macOS serial implementations and both detectors.

## HIDLampArrayController

- Device: HID LampArray (`Lighting And Illumination` usage page `0x59`, usage `0x01`). Native detector is `REGISTER_HID_DETECTOR_PU_ONLY`; VID, PID, and interface are unconstrained.
- Behavior: report IDs come from `hid_get_report_descriptor`. Direct GET of `LampArrayAttributes` then SET `LampArrayControl` autonomous `0` and 51-byte `LampMultiUpdate` feature reports of up to eight lamps with intensity `255`. Native does not register when lamp count is 0.
- Safety: `probe-hid-lamp-array` only enumerates. `set-hid-lamp-array` requires `--confirm-reversible-write` and one matching endpoint. Klipsch Lumina is excluded. Before entering Direct mode the driver checks descriptor framing, distinct report IDs, the 23-byte attributes response and its ID. It accepts one color per lamp starting at zero, up to the reported count. A failed update stops further frames and attempts autonomous mode once on the original handle. This cannot restore an earlier custom color.
- December review covered the 29-byte per-lamp report, audio device kinds, the Menu and modifier key indices and numbered labels for unnamed lamps. The CLI directly addresses lamp indices. It does not request individual lamp positions. Dense maps larger than 64 MiB return an empty layout. The synchronous writer finishes before its handle drops and has no device thread to join.
- The parser takes the active report ID at each Feature field, following the [HID 1.11 item rules](https://www.usb.org/sites/default/files/hid1_11.pdf) in sections 6.2.2.7 and 6.2.2.8. An ID inherited at collection entry may change before the first field. Conflicting IDs on actual fields still stop the update.
- A nested vendor collection cannot supply or override a lighting report ID. When that collection ends, the parser resumes the enclosing lighting report. A missing control ID stops the command before any transfer.
- Verification used simulated reports, including invalid lengths and IDs, partial updates, transfer failures and a failed recovery. No physical device was opened.
- Deleted native files: the `HIDLampArrayController` tree including detector, HID parser helper, and RGB controller.

## CorsairICueLinkController

- Device: Corsair iCUE Link System Hub `1B1C:0C3F`, interface 0, usage `FF42:0001`.
- Behavior: 513-byte writes and 512-byte timed reads. Software mode, firmware query, device-list parse, then Direct color endpoint chunks of 508 bytes. Hardware-mode destructor is not sent by the one-shot CLI.
- Safety: `probe-corsair-icue-link` is enumeration only. `set-corsair-icue-link` requires `--confirm-reversible-write`. No hub was opened.
- Verification: 19/19 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CorsairICueLinkController` tree including protocol and detector.

## CorsairLightingNodeController

- Devices: Lighting Node Core/Pro, Commander Pro, LS100, 1000D Obsidian, SPEC OMEGA RGB, LT100.
- Behavior: 65-byte output and 17-byte input. Direct is planar RGB in 50-LED chunks, two channels, max 204 LEDs each. Direct forces brightness 100.
- Safety: `probe-corsair-lighting-node` is enumeration only. `set-corsair-lighting-node` requires `--confirm-reversible-write` and a channel index. No device was opened.
- Verification: 17/17 driver tests, strict Clippy, and the app guard test.
- Deleted native files: the `CorsairLightingNodeController` tree including detector.

## GaiZongGaiKeyboardController

- Devices: GaiZhongGai VID `3061` on interface 3: 68+4 PRO, 42 PRO, Dial, LightBoard, RGB HUB Green/Blue, 17+4+Touch PRO, 17 PRO, and 20 PRO.
- Behavior: native `SendColors` GRB packets, 2 ms gaps, and hub chunking. Light-board and hub sizes are not fixed; keyboards require the native LED counts.
- Safety: `probe-gaizonggai` is enumeration only. `set-gaizonggai` requires `--confirm-reversible-write` and refuses more than one match of the named model. No device was opened.
- Verification: 10/10 driver tests, strict Clippy, and the app guard test.
- Deleted native files: `GaiZhongGaiController.cpp`, `GaiZhongGaiController.h`, `GaiZhongGaiControllerDetect.cpp`, `RGBController_GaiZhongGai.cpp`, `RGBController_GaiZhongGai.h`.

## WootingKeyboardController

- Devices: legacy Atmel `03EB:FF01/FF02` on usage page `1337`, and modern `31E3` One/Two/60HE/80HE/UwU PIDs in Xbox, DirectInput, and disabled variants.
- Behavior: color-init command `33`, then V1 five-bank reports, V2 `00 D0 DA 0B`, or V3 `04 D1 DA 0B` RGB565 bodies with CRC-16/CCITT where native uses it.
- Safety: `probe-wooting` is enumeration only. `set-wooting` requires `--confirm-reversible-write` and refuses more than one match. No keyboard was opened.
- Verification: 10/10 driver tests, strict Clippy, and the app guard test.
- Deleted native files: `WootingKeyboardController.cpp`, `WootingKeyboardController.h`, `WootingKeyboardControllerDetect.cpp`, `RGBController_WootingKeyboard.cpp`, `RGBController_WootingKeyboard.h`, plus the V1/V2/V3 subtrees.

## AlienwareMonitorController

- Devices: AW3225QF `187C:1013` and AW3423DWF `187C:100E`.
- Behavior: three LEDs, Logo, Number, and Power Button. AW3225QF sends the native init reports, then one 65-byte color report per LED with a 50 ms gap. AW3423DWF logs in with the native challenge key, then sends the 193-byte color report and waits 200 ms.
- Safety: `probe-alienware-monitor` is enumeration only. Both writes require `--confirm-reversible-write` and refuse more than one match. No monitor was opened during validation.
- Windows limitation: the native HID backend lacks input control transfers. The AW3423DWF command refuses before opening the monitor or sending initialization reports. The AW3225QF path checks color count before initialization.
- Verification: driver tests, strict Clippy, the app guard test and a Windows preflight refusal test. No physical monitor evidence.
- Deleted native files: both `AlienwareAW3423DWFController` and `AlienwareMonitorController` trees.

## HoltekController

- Devices: Holtek mouse `04D9:A070` interface 1 usage `FF00:0002`, and mousemat `04D9:A1FA` interface 2. Windows also requires mousemat usage `FF00:FF00`. Linux and macOS match interface 2 even when usage fields are unavailable. Linux may lack a hidraw node for this interface, so a selector match alone does not establish access.
- Behavior: A070 color and mode feature reports, and the A1FA 9-byte mode report. Upstream marks both `@save :x:`. The A070 mode packet still carries the native save byte `0x01` because that is the mode command, not a separate flash command.
- Safety: `probe-holtek` is enumeration only. Writes require `--confirm-reversible-write`.
- Verification: 9/9 driver tests, strict Clippy, and the app guard test. No HID device was opened.
- Deleted native files: both `HoltekA070Controller` and `HoltekA1FAController` trees, including their detectors and RGB controllers.

## CorsairHydro2Controller

- Device: Corsair H100i v2 `1B1C:0C09`, USB bulk OUT `0x02` and IN `0x82`.
- Behavior: one pump LED. The 19-byte packet is `10 R G B`, with the enable byte cleared when the color is black. A short 32-byte reply reruns the native reset plus four vendor control transfers.
- Transport: `openrustygb-transport-usb` bulk, control, and reset. Not HID and not serial.
- Safety: `probe-corsair-hydro2` enumerates descriptors only. `set-corsair-hydro2` requires `--confirm-reversible-write`. No device was opened during validation.
- Verification: 3/3 driver tests, strict Clippy, and the app guard test.
- Deleted native files: `CorsairHydro2Controller.cpp`, `CorsairHydro2Controller.h`, `CorsairHydro2ControllerDetect.cpp`, `RGBController_CorsairHydro2.cpp`, `RGBController_CorsairHydro2.h`.

## AMBXController

- Device: Philips amBX `0471:083F`, USB interrupt OUT endpoint `0x02`.
- Behavior: five Direct colors in native order Left, Right, Wall Left, Wall Center, Wall Right. Each packet is `A1 <light-id> 03 R G B`, followed by the native 2 ms gap.
- Transport: `openrustygb-transport-usb` uses `nusb` interrupt transfers. Windows requires WinUSB on the target interface. The one-shot CLI omits the native process-exit blackout so the colors remain after the command exits.
- Safety: `probe-ambx` reads USB descriptors only. `set-ambx` requires `--confirm-reversible-write` and refuses zero or multiple matches. No device was opened during validation.
- Verification: 4/4 driver packet tests, strict Clippy, and the app guard test.
- Deleted native files: `AMBXController.cpp`, `AMBXController.h`, `AMBXControllerDetect.cpp`, `RGBController_AMBX.cpp`, `RGBController_AMBX.h`.

## GigabyteAorusLaptopController

- Devices: Aorus 17X keyboard/backlight `0414:7A3F/7A42` and Aorus 15BKF keyboard/backlight `0414:7A43/7A44`, interface 3, usage `FF01:0001`.
- Behavior: keyboard and backlight mode sets, 9-byte feature reports with the native checksum, Direct, hardware effects, and the 101-key Custom transfer.
- Safety: `probe-aorus-laptop` is enumeration only. Writes require `--confirm-reversible-write`. Custom is keyboard-only. No device was opened during validation.
- Verification: 6/6 driver tests, strict Clippy, and the app guard test.
- Deleted native files: `GigabyteAorusLaptopController.cpp`, `GigabyteAorusLaptopController.h`, `GigabyteAorusLaptopControllerDetect.cpp`, `RGBController_GigabyteAorusLaptop.cpp`, `RGBController_GigabyteAorusLaptop.h`.
