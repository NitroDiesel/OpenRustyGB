# December 2026 upstream differences

Target [OpenRGB 68d357ca](https://github.com/CalcProgrammer1/OpenRGB/commit/68d357ca6d6ba8c088170236ca9dfc53f3c5a045) replaces [the August pin](https://github.com/CalcProgrammer1/OpenRGB/commit/8121ee29f46d58f90a56348eb5bf7a64f52f923b). The range spans 453 commits, 519 file changes with rename detection and 530 paths when both sides of a rename count separately. The table uses the latter throughout.

The checked inventory maps 205 families and 249 detector files to a workspace with 208 Rust driver packages. The supplied local reference matched the December tree across 2,424 tracked paths. Run `cargo xtask compare-reference <path>` to check the family and detector path sets only. Run `git diff --no-renames 8121ee29 68d357ca -- Controllers/<family>` in an upstream clone to inspect one row.

## What remains

The [hardware catalog](hardware-catalog.md) tracks registration coverage below
the family level. The Rust tests check all PCI and USB serial identities and
compare fixed HID entries with the current platform's selectors. They also
check the 18 dedicated lighting routes separately. The queue below stays open for
protocol, lifecycle and failure-handling review.

- [Ten added families](ported-families.md#december-2026-additions) have Rust implementations. Framework EC and both MSI motherboard families stop at offline plans. None of the ten has physical test evidence.
- 81 retained families have changed files. Two GPU tables were refreshed. Of the other 79, four have had their December changes checked offline and 75 still need that review. The two GPU families still need behavior checks too. Another 114 retained directories have no direct path changes. Changes in shared code can affect them too.
- Gainward and PNY moved under Palit upstream. Palit now lists 69 rows and
  separates V1 block writes from V2 byte plans. Review overlapping routes
  before retiring the separate Rust drivers.
- Only the wired Haste 2 has a user-confirmed three-second CLI preview. Verify matching, writes, recovery and teardown on each device before declaring support.
- Linux and macOS hardware validation, full SDK and profile compatibility, native plugin alternatives, broader desktop device editing, OS integration and installers remain open. [Native CI](../platforms.md#verification) covers offline desktop startup on Linux and macOS.

## Controller change queue

Each row stays open until matching, packet behavior, failure handling and tests have been compared. The numbers count paths, not devices.

| Upstream directory | Paths | Rust owner | Review status |
| --- | ---: | --- | --- |
| ASRockSMBusController | 5 | [asrock-smbus](../../crates/drivers/asrock-smbus) | Review pending |
| AcerNitroHidKeyboardController | 7 | [acer-nitro-hid](../../crates/drivers/acer-nitro-hid) | Review pending |
| AlienwareController | 4 | [alienware](../../crates/drivers/alienware) | Review pending |
| AlienwareMonitorController | 6 | [alienware-monitor](../../crates/drivers/alienware-monitor) | Review pending |
| ArcticController | 1 | [arctic-rgb-controller](../../crates/drivers/arctic-rgb-controller) | Review pending |
| AresonController | 1 | [areson-mice](../../crates/drivers/areson-mice) | Review pending |
| AsusAuraCoreController | 5 | [asus-aura-core](../../crates/drivers/asus-aura-core) | Review pending |
| AsusAuraGPUController | 2 | [asus-aura-gpu](../../crates/drivers/asus-aura-gpu) | Review pending |
| AsusAuraUSBController | 30 | [asus-aura-usb](../../crates/drivers/asus-aura-usb) | USB IDs checked. The Omni Receiver needs an exposed LampArray. Strix LC III uses its own four-LED frame. |
| AsusLegacyUSBController | 4 | [asus-legacy-usb](../../crates/drivers/asus-legacy-usb) | Review pending |
| AsusMonitorController | 1 | [asus-monitor](../../crates/drivers/asus-monitor) | Review pending |
| AsusTUFLaptopController | 1 | [asus-tuf-laptop](../../crates/drivers/asus-tuf-laptop) | Review pending |
| BlinkyTapeController | 1 | [blinkytape](../../crates/drivers/blinkytape) | Review pending |
| CherryKeyboardController | 1 | [cherry-keyboard](../../crates/drivers/cherry-keyboard) | December change checked offline. Custom updates send Begin, seven color reports and End. Tests cover lost replies, short writes and cleanup. |
| ClevoKeyboardController | 5 | [clevo-keyboard](../../crates/drivers/clevo-keyboard) | Review pending |
| ColorfulGPUController | 4 | [colorful-gpu](../../crates/drivers/colorful-gpu) | Review pending |
| CoolerMasterController | 15 | [cooler-master](../../crates/drivers/cooler-master) | Review pending |
| CorsairHydro2Controller | 1 | [corsair-hydro2](../../crates/drivers/corsair-hydro2) | Review pending |
| CorsairHydroController | 1 | [corsair-hydro](../../crates/drivers/corsair-hydro) | Review pending |
| CorsairHydroPlatinumController | 2 | [corsair-hydro-platinum](../../crates/drivers/corsair-hydro-platinum) | Review pending |
| CorsairLightingNodeController | 2 | [corsair-lighting-node](../../crates/drivers/corsair-lighting-node) | Review pending |
| CorsairPeripheralController | 5 | [corsair-peripheral](../../crates/drivers/corsair-peripheral) | Review pending |
| CorsairPeripheralV2Controller | 9 | [corsair-peripheral-v2](../../crates/drivers/corsair-peripheral-v2) | Review pending |
| CorsairVoidController | 5 | [corsair-void](../../crates/drivers/corsair-void) | New. Void headset left and right colors, guarded three-second preview and lighting handoff. |
| CreativeController | 1 | [creative-xg6](../../crates/drivers/creative-xg6) | Review pending |
| DasKeyboardController | 1 | [das-keyboard](../../crates/drivers/das-keyboard) | Review pending |
| DuckyKeyboardController | 5 | [ducky-keyboard](../../crates/drivers/ducky-keyboard) | Review pending |
| DygmaRaiseController | 1 | [dygma-raise](../../crates/drivers/dygma-raise) | Review pending |
| ENESMBusController | 4 | [ene-smbus](../../crates/drivers/ene-smbus) | Review pending |
| EVGAUSBController | 3 | [evga-usb](../../crates/drivers/evga-usb) | Review pending |
| EVisionKeyboardController | 5 | [evision-keyboard](../../crates/drivers/evision-keyboard) | Review pending |
| EdifierHaloController | 2 | [edifier-halo](../../crates/drivers/edifier-halo) | Review pending |
| FaustusController | 1 | [faustus-keyboard](../../crates/drivers/faustus-keyboard) | Review pending |
| FractalDesignController | 5 | [fractal-design](../../crates/drivers/fractal-design) | New. Scape headset with 12 LEDs. Streaming, custom slot 1 and off require persistent consent because slot selection remains. |
| FrameworkDesktopController | 5 | [framework-desktop](../../crates/drivers/framework-desktop) | New. Linux board and EC identification, 0x013A packet plans with 64-LED chunks and 128-LED cap. No live EC ioctl. |
| GainwardGPUController | 9 | Merged upstream | Check Palit consolidation |
| GalaxGPUController | 2 | [galax-gpu](../../crates/drivers/galax-gpu) | Updated 12 device rows, V2 probe order and V1 direct mode. Remaining behavior needs comparison. |
| GameSirController | 4 | [gamesir-nova-lite-2](../../crates/drivers/gamesir-nova-lite-2) | Review pending |
| GigabyteAorusLaptopController | 1 | [gigabyte-aorus-laptop](../../crates/drivers/gigabyte-aorus-laptop) | Review pending |
| GigabyteRGBFusion2BlackwellGPUController | 1 | [gigabyte-rgb-fusion2-blackwell-gpu](../../crates/drivers/gigabyte-rgb-fusion2-blackwell-gpu) | Updated 33 device rows and tested matching. Remaining behavior needs comparison. |
| GigabyteRGBFusion2GPUController | 1 | [gigabyte-rgb-fusion2-gpu](../../crates/drivers/gigabyte-rgb-fusion2-gpu) | Review pending |
| GigabyteRGBFusion2SMBusController | 6 | [gigabyte-rgb-fusion2-smbus](../../crates/drivers/gigabyte-rgb-fusion2-smbus) | Review pending |
| GigabyteRGBFusion2USBController | 7 | [gigabyte-rgb-fusion2-usb](../../crates/drivers/gigabyte-rgb-fusion2-usb) | Review pending |
| GigabyteRGBFusionGPUController | 2 | [gigabyte-rgb-fusion-gpu](../../crates/drivers/gigabyte-rgb-fusion-gpu) | Review pending |
| GigabyteSuperIORGBController | 3 | [gigabyte-superio-rgb](../../crates/drivers/gigabyte-superio-rgb) | Review pending |
| GoveeController | 5 | [govee](../../crates/drivers/govee) | Review pending |
| HIDLampArrayController | 3 | [hid-lamp-array](../../crates/drivers/hid-lamp-array) | December changes checked offline. See [reports and failure handling](ported-families.md#hidlamparraycontroller). Live per-lamp discovery remains open. |
| HYTEMousematController | 2 | [hyte-mousemat](../../crates/drivers/hyte-mousemat) | Review pending |
| HYTENexusController | 2 | [hyte-nexus](../../crates/drivers/hyte-nexus) | Review pending |
| HoltekController | 8 | [holtek](../../crates/drivers/holtek) | A1FA platform selectors checked. Linux access without a hidraw node and device behavior remain open. |
| HyperXMicrophoneV2Controller | 1 | [hyperx-microphone-v2](../../crates/drivers/hyperx-microphone-v2) | December change checked offline. QuadCast 2 S already has the corrected 9 rows by 12 columns. Driver and explorer tests cover row boundaries. |
| JGINYUEInternalUSBV2Controller | 1 | [jginyue-internal-usb-v2](../../crates/drivers/jginyue-internal-usb-v2) | Review pending |
| KingstonFuryDRAMController | 1 | [kingston-fury-dram](../../crates/drivers/kingston-fury-dram) | Review pending |
| KlipschLuminaController | 5 | [klipsch-lumina](../../crates/drivers/klipsch-lumina) | New. ProMedia Lumina direct and firmware effects, 12 LEDs. Excluded from generic LampArray routing. Windows state read unavailable, commands refuse there. |
| LenovoControllers | 5 | [lenovo-usb](../../crates/drivers/lenovo-usb) | Review pending |
| LenovoMotherboardController | 5 | [lenovo-motherboard](../../crates/drivers/lenovo-motherboard) | Review pending |
| LianLiController | 4 | [lian-li](../../crates/drivers/lian-li) | Review pending |
| LogitechController | 21 | [logitech](../../crates/drivers/logitech) | Review pending |
| MSIClutchController | 5 | [msi-clutch](../../crates/drivers/msi-clutch) | New. Clutch GM11 mode transactions, palette and motion controls. Every change requires persistent consent. |
| MSIFunctionLEDSuperIOController | 5 | [msi-function-led-superio](../../crates/drivers/msi-function-led-superio) | New. MS-7B78 board and chip checks and register plans. Offline only, no Super I/O access. |
| MSIGPUController | 5 | [msi-gpu](../../crates/drivers/msi-gpu) | Review pending |
| MSILaptopController | 4 | [msi-laptop](../../crates/drivers/msi-laptop) | Keyboard chunking and GE68HX lightbar plans tested. Live control review pending. |
| MSIMotherboardController | 11 | [msi-motherboard](../../crates/drivers/msi-motherboard) | Review pending |
| MSIMysticLightSMBusController | 5 | [msi-mystic-light-smbus](../../crates/drivers/msi-mystic-light-smbus) | New. MS-7B78 identity and signature checks, zone, direct and JRAINBOW plans. Offline only, no SMBus transfers. |
| MarsbackM1Controller | 5 | [marsback-m1](../../crates/drivers/marsback-m1) | New. M1 keyboard with 87 direct colors, separate backlight and underglow commands and explicit save. Writes require persistent consent. |
| MountainKeyboardController | 1 | [mountain-keyboard](../../crates/drivers/mountain-keyboard) | December change checked offline. Everest 60 slash uses LED 94 and Up Arrow uses 99. The packet test checks all 147 addresses for duplicates. |
| NVIDIAIlluminationController | 2 | [nvidia-illumination](../../crates/drivers/nvidia-illumination) | 39 PCI rows and RGBW flags checked. Runtime review pending. |
| NZXTHue2Controller | 6 | [nzxt-hue2](../../crates/drivers/nzxt-hue2) | Review pending |
| NZXTHuePlusController | 3 | [nzxt-hue-plus](../../crates/drivers/nzxt-hue-plus) | Review pending |
| NanoleafController | 2 | [nanoleaf](../../crates/drivers/nanoleaf) | Review pending |
| NollieController | 7 | [nollie](../../crates/drivers/nollie) | USB serial identification and frame plans tested. Map confirmation and serial transport pending. |
| PNYARGBEpicXGPUController | 1 | [pny-argb-epic-x-gpu](../../crates/drivers/pny-argb-epic-x-gpu) | Review pending |
| PNYGPUController | 5 | Merged upstream | Check Palit consolidation |
| PNYLovelaceGPUController | 1 | [pny-lovelace-gpu](../../crates/drivers/pny-lovelace-gpu) | Review pending |
| PalitGPUController | 13 | [palit-gpu](../../crates/drivers/palit-gpu) | Reconcile Gainward and PNY routing with merged Palit. |
| PowerColorGPUController | 1 | [powercolor-gpu](../../crates/drivers/powercolor-gpu) | Review pending |
| QMKController | 6 | [qmk](../../crates/drivers/qmk) | Review pending |
| RazerController | 7 | [razer](../../crates/drivers/razer) | Review pending |
| RealtekARGBController | 2 | [realtek-argb](../../crates/drivers/realtek-argb) | Review pending |
| RedragonController | 1 | [redragon-mice](../../crates/drivers/redragon-mice) | Review pending |
| RetroidAYNController | 5 | [retroid-ayn](../../crates/drivers/retroid-ayn) | New. Linux multicolor stick LEDs. Per-LED channel order, brightness and direct colors via fixed sysfs paths. |
| RoccatController | 9 | [roccat](../../crates/drivers/roccat) | Vulcan II Mini rejects unidentified pairs of HID collections. Full family review pending. |
| RoyuanKeyboardController | 8 | [royuan-keyboard](../../crates/drivers/royuan-keyboard) | Review pending |
| SapphireGPUController | 1 | [sapphire-gpu](../../crates/drivers/sapphire-gpu) | Review pending |
| SinowealthController | 16 | [sinowealth](../../crates/drivers/sinowealth) | Review pending |
| SkydimoSerialController | 4 | [skydimo-serial](../../crates/drivers/skydimo-serial) | Review pending |
| SteelSeriesController | 5 | [steelseries](../../crates/drivers/steelseries) | Review pending |
| TForceXtreemController | 1 | [tforce-xtreem](../../crates/drivers/tforce-xtreem) | Review pending |
| ThrustmasterSolController | 1 | [thrustmaster-sol](../../crates/drivers/thrustmaster-sol) | Review pending |
| TurtleBeachKP7Controller | 5 | [turtle-beach-kp7](../../crates/drivers/turtle-beach-kp7) | New. KP7 direct frames with 33 colors and a guarded three-second preview. |
| ValveSteamMachineController | 10 | [valve-steam-machine](../../crates/drivers/valve-steam-machine) | Review pending |
| ZotacBlackwellGPUController | 2 | [zotac-blackwell-gpu](../../crates/drivers/zotac-blackwell-gpu) | Review pending |
| ZotacV2GPUController | 1 | [zotac-v2-gpu](../../crates/drivers/zotac-v2-gpu) | Review pending |

## Shared and product changes

The following 114 paths need behavioral review outside the controller directories. Prioritize detection and bus access, the SDK client and server, profile interoperability and startup. The Rust desktop replaces the Qt interface. Check workflows and keyboard access directly.

| File or directory | Changed paths |
| --- | ---: |
| .gitlab-ci.yml | 1 |
| AutoStart | 7 |
| DetectionManager.cpp | 1 |
| DetectionManager.h | 1 |
| Documentation | 5 |
| NetworkClient.cpp | 1 |
| NetworkClient.h | 1 |
| NetworkServer.cpp | 1 |
| OpenRGB.pro | 1 |
| PluginManager.cpp | 1 |
| ProfileManager.cpp | 1 |
| ProfileManager.h | 1 |
| RGBController | 2 |
| ResourceManager.cpp | 1 |
| SPDAccessor | 5 |
| StringUtils.cpp | 1 |
| StringUtils.h | 1 |
| cli.cpp | 1 |
| cli.h | 1 |
| debian | 2 |
| dependencies | 8 |
| dmiinfo | 2 |
| fair_mutex.h | 1 |
| fedora | 1 |
| flatpak | 1 |
| hidapi_wrapper | 1 |
| i2c_smbus | 8 |
| net_port | 2 |
| pci_ids | 1 |
| precompiled_header.h | 1 |
| qt | 40 |
| scripts | 7 |
| serial_port | 1 |
| startup | 2 |
| super_io | 2 |
