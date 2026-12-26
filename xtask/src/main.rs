#![forbid(unsafe_code)]

mod portable;

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const UPSTREAM_COMMIT: &str = "68d357ca6d6ba8c088170236ca9dfc53f3c5a045";
const PINNED_CONTROLLER_FAMILIES: usize = 205;
const PINNED_DETECTOR_SOURCES: usize = 249;
const PORTED_FAMILIES: &[(&str, &str)] = &[
    ("A4TechController", "a4tech-bloody"),
    ("AMBXController", "ambx"),
    ("AMDWraithPrismController", "amd-wraith-prism"),
    ("AOCKeyboardController", "aoc-keyboard"),
    ("AOCMouseController", "aoc-gm500-mouse"),
    ("AOCMousematController", "aoc-amm700-mousemat"),
    ("ASRockPolychromeUSBController", "asrock-polychrome-usb"),
    ("ASRockSMBusController", "asrock-smbus"),
    ("AcerNitroHidKeyboardController", "acer-nitro-hid"),
    ("AlienwareController", "alienware"),
    ("AlienwareKeyboardController", "alienware-keyboard"),
    ("AlienwareMonitorController", "alienware-monitor"),
    ("AnnePro2Controller", "anne-pro-2"),
    ("ArcticController", "arctic-rgb-controller"),
    ("AresonController", "areson-mice"),
    ("AsusAuraCoreController", "asus-aura-core"),
    ("AsusAuraGPUController", "asus-aura-gpu"),
    ("AsusAuraUSBController", "asus-aura-usb"),
    ("AsusLegacyUSBController", "asus-legacy-usb"),
    ("AsusMonitorController", "asus-monitor"),
    ("AsusTUFLaptopController", "asus-tuf-laptop"),
    ("BlinkyTapeController", "blinkytape"),
    ("CherryKeyboardController", "cherry-keyboard"),
    ("ClevoKeyboardController", "clevo-keyboard"),
    ("ClevoLightbarController", "clevo-lightbar"),
    ("ColorfulGPUController", "colorful-gpu"),
    ("ColorfulTuringGPUController", "colorful-turing-gpu"),
    ("CoolerMasterController", "cooler-master"),
    ("CorsairCommanderCoreController", "corsair-commander-core"),
    ("CorsairController", "corsair-device-guard"),
    ("CorsairDRAMController", "corsair-dram"),
    ("CorsairHydro2Controller", "corsair-hydro2"),
    ("CorsairHydroController", "corsair-hydro"),
    ("CorsairHydroPlatinumController", "corsair-hydro-platinum"),
    ("CorsairICueLinkController", "corsair-icue-link"),
    ("CorsairLightingNodeController", "corsair-lighting-node"),
    ("CorsairPeripheralController", "corsair-peripheral"),
    ("CorsairPeripheralV2Controller", "corsair-peripheral-v2"),
    ("CorsairVengeanceController", "corsair-vengeance"),
    ("CorsairVoidController", "corsair-void"),
    ("CougarController", "cougar"),
    ("CreativeController", "creative-xg6"),
    ("CrucialController", "crucial"),
    ("CryorigH7QuadLumiController", "cryorig-h7-quad-lumi"),
    ("DDPController", "ddp"),
    ("DMXController", "dmx"),
    ("DRGBController", "drgb"),
    ("DarkProject", "dark-project-kd3b-v2"),
    ("DasKeyboardController", "das-keyboard"),
    ("DebugController", "debug"),
    ("DreamCheekyController", "dream-cheeky-webmail-notifier"),
    ("DuckyKeyboardController", "ducky-keyboard"),
    ("DygmaRaiseController", "dygma-raise"),
    ("E131Controller", "e131"),
    ("EKController", "ek-loop-connect"),
    ("ENESMBusController", "ene-smbus"),
    ("EVGAAmpereGPUController", "evga-ampere-gpu"),
    ("EVGAGP102GPUController", "evga-gp102-gpu"),
    ("EVGAPascalGPUController", "evga-pascal-gpu"),
    ("EVGASMBusController", "evga-acx30-smbus"),
    ("EVGATuringGPUController", "evga-turing-gpu"),
    ("EVGAUSBController", "evga-usb"),
    ("EVisionKeyboardController", "evision-keyboard"),
    ("EdifierHaloController", "edifier-halo"),
    ("ElgatoKeyLightController", "elgato-key-light"),
    ("ElgatoLightStripController", "elgato-light-strip"),
    ("EspurnaController", "espurna"),
    ("FanBusController", "fan-bus"),
    ("FaustusController", "faustus-keyboard"),
    ("FnaticStreakController", "fnatic-streak"),
    ("FractalDesignController", "fractal-design"),
    ("FrameworkDesktopController", "framework-desktop"),
    ("GaiZongGaiKeyboardController", "gaizonggai-keyboard"),
    ("GalaxGPUController", "galax-gpu"),
    ("GameSirController", "gamesir-nova-lite-2"),
    ("GigabyteAorusCPUCoolerController", "gigabyte-aorus-atc800"),
    ("GigabyteAorusLaptopController", "gigabyte-aorus-laptop"),
    ("GigabyteAorusMouseController", "gigabyte-aorus-m2"),
    ("GigabyteAorusPCCaseController", "gigabyte-aorus-c300-glass"),
    ("GigabyteCastor3Controller", "gigabyte-castor3"),
    (
        "GigabyteRGBFusion2BlackwellGPUController",
        "gigabyte-rgb-fusion2-blackwell-gpu",
    ),
    (
        "GigabyteRGBFusion2DRAMController",
        "gigabyte-rgb-fusion2-dram",
    ),
    (
        "GigabyteRGBFusion2GPUController",
        "gigabyte-rgb-fusion2-gpu",
    ),
    (
        "GigabyteRGBFusion2SMBusController",
        "gigabyte-rgb-fusion2-smbus",
    ),
    (
        "GigabyteRGBFusion2USBController",
        "gigabyte-rgb-fusion2-usb",
    ),
    ("GigabyteRGBFusionController", "gigabyte-rgb-fusion"),
    ("GigabyteRGBFusionGPUController", "gigabyte-rgb-fusion-gpu"),
    ("GigabyteSuperIORGBController", "gigabyte-superio-rgb"),
    ("GoveeController", "govee"),
    ("HIDLampArrayController", "hid-lamp-array"),
    ("HPOmen30LController", "hp-omen-30l"),
    ("HPOmenLaptopController", "hp-omen-laptop"),
    ("HYTEKeyboardController", "hyte-keeb-tkl"),
    ("HYTEMousematController", "hyte-mousemat"),
    ("HYTENexusController", "hyte-nexus"),
    ("HoltekController", "holtek"),
    ("HyperXDRAMController", "hyperx-dram"),
    ("HyperXKeyboardController", "hyperx-keyboard"),
    ("HyperXMicrophoneController", "hyperx-microphone"),
    ("HyperXMicrophoneV2Controller", "hyperx-microphone-v2"),
    ("HyperXMouseController", "hyperx-mouse"),
    ("HyperXMousematController", "hyperx-mousemat"),
    ("InstantMouseController", "instant-mice"),
    ("IntelArcA770LEController", "intel-arc-a770-le"),
    ("IonicoController", "ionico"),
    ("JGINYUEInternalUSBController", "jginyue-internal-usb"),
    ("JGINYUEInternalUSBV2Controller", "jginyue-internal-usb-v2"),
    ("KasaSmartController", "kasa-smart"),
    ("KeychronKeyboardController", "keychron-keyboard"),
    ("KingstonFuryDRAMController", "kingston-fury-dram"),
    ("KlipschLuminaController", "klipsch-lumina"),
    ("LEDStripController", "led-strip"),
    ("LGMonitorController", "lg-monitor"),
    ("LIFXController", "lifx"),
    ("LaviewTechnologyController", "glorious-model-i"),
    (
        "LegoDimensionsToypadBaseController",
        "lego-dimensions-toypad",
    ),
    ("LenovoControllers", "lenovo-usb"),
    ("LenovoMotherboardController", "lenovo-motherboard"),
    ("LexipMouseController", "lexip-np93-alpha"),
    ("LianLiController", "lian-li"),
    ("LightSaltController", "light-salt"),
    ("LinuxLEDController", "linux-led"),
    ("LogitechController", "logitech"),
    ("LuxaforController", "luxafor-flag"),
    ("MNTKeyboardController", "mnt-keyboard"),
    ("MSI3ZoneController", "msi-3-zone-keyboard"),
    ("MSIClutchController", "msi-clutch"),
    (
        "MSIFunctionLEDSuperIOController",
        "msi-function-led-superio",
    ),
    ("MSIGPUController", "msi-gpu"),
    ("MSIKeyboardController", "msi-keyboard"),
    ("MSILaptopController", "msi-laptop"),
    ("MSIMonitorController", "msi-monitor"),
    ("MSIMotherboardController", "msi-motherboard"),
    ("MSIMysticLightSMBusController", "msi-mystic-light-smbus"),
    ("MSIOptixController", "msi-optix"),
    ("MSIRGBController", "msi-rgb"),
    ("MSIVigorController", "msi-vigor-gk30"),
    ("MadCatzCyborgController", "madcatz-cyborg-light"),
    ("ManliGPUController", "manli-gpu"),
    ("MarsbackM1Controller", "marsback-m1"),
    ("MintakaKeyboardController", "mintaka-keyboard"),
    ("MountainKeyboardController", "mountain-keyboard"),
    ("N5312AController", "n5312a-mouse"),
    ("NVIDIAIlluminationController", "nvidia-illumination"),
    ("NZXTHue1Controller", "nzxt-hue1"),
    ("NZXTHue2Controller", "nzxt-hue2"),
    ("NZXTHuePlusController", "nzxt-hue-plus"),
    ("NZXTKrakenController", "nzxt-kraken"),
    ("NZXTMouseController", "nzxt-lift-mouse"),
    ("NanoleafController", "nanoleaf"),
    ("NollieController", "nollie"),
    ("NvidiaESAController", "nvidia-esa-xps-730x"),
    ("OKSController", "oks-keyboard"),
    ("PNYARGBEpicXGPUController", "pny-argb-epic-x-gpu"),
    ("PNYLovelaceGPUController", "pny-lovelace-gpu"),
    ("PalitGPUController", "palit-gpu"),
    ("PatriotViperController", "patriot-viper"),
    ("PatriotViperMouseController", "patriot-viper-v550"),
    ("PatriotViperSteelController", "patriot-viper-steel"),
    ("PhilipsHueController", "philips-hue"),
    ("PhilipsWizController", "philips-wiz"),
    ("PowerColorGPUController", "powercolor-gpu"),
    ("QMKController", "qmk"),
    ("RazerController", "razer"),
    ("RealtekARGBController", "realtek-argb"),
    ("RealtekBridgeController", "realtek-bridge"),
    ("RedSquareKeyroxController", "red-square-keyrox"),
    ("RedragonController", "redragon-mice"),
    ("RetroidAYNController", "retroid-ayn"),
    ("RobobloqLightStripController", "robobloq-light-strip"),
    ("RoccatController", "roccat"),
    ("RoyuanKeyboardController", "royuan-keyboard"),
    ("SRGBmodsController", "srgbmods"),
    ("SapphireGPUController", "sapphire-gpu"),
    ("SayoDeviceController", "sayodevice-e1"),
    ("SeagateController", "seagate"),
    ("SinowealthController", "sinowealth"),
    ("SkydimoHIDController", "skydimo-sk0902"),
    ("SkydimoSerialController", "skydimo-serial"),
    ("SkyloongController", "skyloong-gk104-pro"),
    ("SonyGamepadController", "sony-gamepad"),
    ("SteelSeriesController", "steelseries"),
    ("StreamDeckController", "elgato-stream-deck-mk2"),
    ("TForceXtreemController", "tforce-xtreem"),
    ("TecknetController", "tecknet-m008"),
    (
        "ThermaltakePoseidonZRGBController",
        "thermaltake-poseidon-z-rgb",
    ),
    ("ThermaltakeRiingController", "thermaltake-riing"),
    ("ThingMController", "thingm-blink1-mk2"),
    ("ThrustmasterSolController", "thrustmaster-sol"),
    ("TrustController", "trust-gxt"),
    ("TurtleBeachKP7Controller", "turtle-beach-kp7"),
    ("ValkyrieKeyboardController", "valkyrie-vk99"),
    ("ValveSteamMachineController", "valve-steam-machine"),
    ("ViewSonicController", "viewsonic-monitor"),
    ("WinbondGamingKeyboardController", "winbond-gaming-keyboard"),
    ("WitmodKeyboardController", "witmod-keyboard"),
    ("WootingKeyboardController", "wooting-keyboard"),
    ("WushiController", "wushi-l50"),
    ("XPGSummonerKeyboardController", "xpg-summoner"),
    ("YeelightController", "yeelight"),
    ("ZETKeyboardController", "zet-keyboard"),
    ("ZalmanZSyncController", "zalman-z-sync"),
    ("ZotacBlackwellGPUController", "zotac-blackwell-gpu"),
    ("ZotacTuringGPUController", "zotac-turing-gpu"),
    ("ZotacV2GPUController", "zotac-v2-gpu"),
];
// Paths identify upstream coverage targets. They do not establish device behavior.
const DETECTOR_PATHS: &[&str] = &[
    "Controllers/A4TechController/BloodyB820RController/BloodyB820RControllerDetect.cpp",
    "Controllers/A4TechController/BloodyMouseController/BloodyMouseControllerDetect.cpp",
    "Controllers/AMBXController/AMBXControllerDetect.cpp",
    "Controllers/AMDWraithPrismController/AMDWraithPrismControllerDetect.cpp",
    "Controllers/AOCKeyboardController/AOCKeyboardControllerDetect.cpp",
    "Controllers/AOCMouseController/AOCMouseControllerDetect.cpp",
    "Controllers/AOCMousematController/AOCMousematControllerDetect.cpp",
    "Controllers/ASRockPolychromeUSBController/ASRockPolychromeUSBControllerDetect.cpp",
    "Controllers/ASRockSMBusController/ASRockGPUSMBusController/ASRockGPUSMBusControllerDetect.cpp",
    "Controllers/ASRockSMBusController/ASRockSMBusControllerDetect.cpp",
    "Controllers/AcerNitroHidKeyboardController/AcerHidKeyboardControllerDetect.cpp",
    "Controllers/AlienwareController/AlienwareControllerDetect.cpp",
    "Controllers/AlienwareKeyboardController/AlienwareAW410KController/AlienwareAW410KControllerDetect.cpp",
    "Controllers/AlienwareKeyboardController/AlienwareAW510KController/AlienwareAW510KControllerDetect.cpp",
    "Controllers/AlienwareMonitorController/AlienwareAW3226QController/AlienwareAW3226QControllerDetect.cpp",
    "Controllers/AlienwareMonitorController/AlienwareAW3423DWFController/AlienwareAW3423DWFControllerDetect.cpp",
    "Controllers/AlienwareMonitorController/AlienwareMonitorController/AlienwareMonitorControllerDetect.cpp",
    "Controllers/AnnePro2Controller/AnnePro2ControllerDetect.cpp",
    "Controllers/ArcticController/ArcticControllerDetect.cpp",
    "Controllers/AresonController/AresonControllerDetect.cpp",
    "Controllers/AsusAuraCoreController/AsusAuraCoreController/AsusAuraCoreControllerDetect.cpp",
    "Controllers/AsusAuraCoreController/AsusAuraCoreLaptopController/AsusAuraCoreLaptopControllerDetect.cpp",
    "Controllers/AsusAuraGPUController/AsusAuraGPUControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusAuraHeadsetStandController/AsusAuraHeadsetStandControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusAuraKeyboardController/AsusAuraKeyboardControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusAuraMonitorController/AsusAuraMonitorControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusAuraMouseController/AsusAuraMouseControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusAuraMouseGen1Controller/AsusAuraMouseGen1ControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusAuraMousematController/AsusAuraMousematControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusAuraRyuoAIOController/AsusAuraRyuoAIOControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusAuraUSBController/AsusAuraUSBControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusROGAllyController/AsusROGAllyControllerDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusROGOmniReceiver/AsusROGOmniReceiverDetect.cpp",
    "Controllers/AsusAuraUSBController/AsusROGStrixLCController/AsusROGStrixLCControllerDetect.cpp",
    "Controllers/AsusLegacyUSBController/AsusCerberusKeyboardController/AsusCerberusKeyboardControllerDetect.cpp",
    "Controllers/AsusLegacyUSBController/AsusSagarisKeyboardController/AsusSagarisKeyboardControllerDetect.cpp",
    "Controllers/AsusLegacyUSBController/AsusStrixClawController/AsusStrixClawControllerDetect.cpp",
    "Controllers/AsusMonitorController/AsusMonitorControllerDetect.cpp",
    "Controllers/AsusTUFLaptopController/AsusTUFLaptopDetect_Linux.cpp",
    "Controllers/AsusTUFLaptopController/AsusTUFLaptopDetect_Windows.cpp",
    "Controllers/BlinkyTapeController/BlinkyTapeControllerDetect.cpp",
    "Controllers/CherryKeyboardController/CherryKeyboardControllerDetect.cpp",
    "Controllers/ClevoKeyboardController/ClevoKeyboardControllerDetect.cpp",
    "Controllers/ClevoLightbarController/ClevoLightbarControllerDetect.cpp",
    "Controllers/ColorfulGPUController/ColorfulGPUControllerDetect.cpp",
    "Controllers/ColorfulTuringGPUController/ColorfulTuringGPUControllerDetect.cpp",
    "Controllers/CoolerMasterController/CoolerMasterControllerDetect.cpp",
    "Controllers/CorsairCommanderCoreController/CorsairCommanderCoreControllerDetect.cpp",
    "Controllers/CorsairDRAMController/CorsairDRAMControllerDetect.cpp",
    "Controllers/CorsairHydro2Controller/CorsairHydro2ControllerDetect.cpp",
    "Controllers/CorsairHydroController/CorsairHydroControllerDetect.cpp",
    "Controllers/CorsairHydroPlatinumController/CorsairHydroPlatinumControllerDetect.cpp",
    "Controllers/CorsairICueLinkController/CorsairICueLinkControllerDetect.cpp",
    "Controllers/CorsairLightingNodeController/CorsairLightingNodeControllerDetect.cpp",
    "Controllers/CorsairPeripheralController/CorsairPeripheralControllerDetect.cpp",
    "Controllers/CorsairPeripheralV2Controller/CorsairPeripheralV2ControllerDetect.cpp",
    "Controllers/CorsairVengeanceController/CorsairVengeanceControllerDetect.cpp",
    "Controllers/CorsairVoidController/CorsairVoidControllerDetect.cpp",
    "Controllers/CougarController/CougarControllerDetect.cpp",
    "Controllers/CreativeController/CreativeSoundBlasterAE5Controller/CreativeSoundBlasterAE5ControllerDetect_Windows.cpp",
    "Controllers/CreativeController/CreativeSoundBlasterXG6Controller/CreativeSoundBlasterXG6ControllerDetect.cpp",
    "Controllers/CrucialController/CrucialControllerDetect.cpp",
    "Controllers/CryorigH7QuadLumiController/CryorigH7QuadLumiControllerDetect.cpp",
    "Controllers/DDPController/DDPControllerDetect.cpp",
    "Controllers/DMXController/DMXControllerDetect.cpp",
    "Controllers/DRGBController/DRGBControllerDetect.cpp",
    "Controllers/DarkProject/DarkProjectControllerDetect.cpp",
    "Controllers/DasKeyboardController/DasKeyboardControllerDetect.cpp",
    "Controllers/DebugController/DebugControllerDetect.cpp",
    "Controllers/DreamCheekyController/DreamCheekyControllerDetect.cpp",
    "Controllers/DuckyKeyboardController/DuckyKeyboardControllerDetect.cpp",
    "Controllers/DuckyKeyboardController/DuckyOneSeriesController/DuckyOneSeriesControllerDetect.cpp",
    "Controllers/DygmaRaiseController/DygmaRaiseControllerDetect.cpp",
    "Controllers/E131Controller/E131ControllerDetect.cpp",
    "Controllers/EKController/EKControllerDetect.cpp",
    "Controllers/ENESMBusController/ENESMBusControllerDetect.cpp",
    "Controllers/ENESMBusController/ROGArionDetect.cpp",
    "Controllers/ENESMBusController/XPGSpectrixS40GDetect_Linux.cpp",
    "Controllers/ENESMBusController/XPGSpectrixS40GDetect_Windows.cpp",
    "Controllers/EVGAAmpereGPUController/EVGAAmpereGPUControllerDetect.cpp",
    "Controllers/EVGAGP102GPUController/EVGAGP102GPUControllerDetect.cpp",
    "Controllers/EVGAPascalGPUController/EVGAPascalGPUControllerDetect.cpp",
    "Controllers/EVGASMBusController/EVGASMBusControllerDetect.cpp",
    "Controllers/EVGATuringGPUController/EVGATuringGPUControllerDetect.cpp",
    "Controllers/EVGAUSBController/EVGAKeyboardController/EVGAKeyboardControllerDetect.cpp",
    "Controllers/EVGAUSBController/EVGAMouseController/EVGAMouseControllerDetect.cpp",
    "Controllers/EVGAUSBController/EVGAX12Controller/EVGAX12ControllerDetect.cpp",
    "Controllers/EVisionKeyboardController/EVisionKeyboardController/EVisionKeyboardControllerDetect.cpp",
    "Controllers/EVisionKeyboardController/EVisionV2KeyboardController/EVisionV2KeyboardControllerDetect.cpp",
    "Controllers/EdifierHaloController/EdifierHaloControllerDetect.cpp",
    "Controllers/ElgatoKeyLightController/ElgatoKeyLightControllerDetect.cpp",
    "Controllers/ElgatoLightStripController/ElgatoLightStripControllerDetect.cpp",
    "Controllers/EspurnaController/EspurnaControllerDetect.cpp",
    "Controllers/FanBusController/FanBusControllerDetect.cpp",
    "Controllers/FnaticStreakController/FnaticStreakControllerDetect.cpp",
    "Controllers/FractalDesignController/FractalDesignScapeController/FractalDesignScapeControllerDetect.cpp",
    "Controllers/FrameworkDesktopController/FrameworkDesktopControllerDetect_Linux.cpp",
    "Controllers/GaiZongGaiKeyboardController/GaiZhongGaiControllerDetect.cpp",
    "Controllers/GalaxGPUController/GalaxGPUControllerDetect.cpp",
    "Controllers/GameSirController/GameSirControllerDetect.cpp",
    "Controllers/GigabyteAorusCPUCoolerController/GigabyteAorusCPUCoolerControllerDetect.cpp",
    "Controllers/GigabyteAorusLaptopController/GigabyteAorusLaptopControllerDetect.cpp",
    "Controllers/GigabyteAorusMouseController/GigabyteAorusMouseControllerDetect.cpp",
    "Controllers/GigabyteAorusPCCaseController/GigabyteAorusPCCaseControllerDetect.cpp",
    "Controllers/GigabyteCastor3Controller/GigabyteCastor3ControllerDetect.cpp",
    "Controllers/GigabyteRGBFusion2BlackwellGPUController/GigabyteRGBFusion2BlackwellGPUControllerDetect.cpp",
    "Controllers/GigabyteRGBFusion2DRAMController/GigabyteRGBFusion2DRAMControllerDetect.cpp",
    "Controllers/GigabyteRGBFusion2GPUController/GigabyteRGBFusion2GPUControllerDetect.cpp",
    "Controllers/GigabyteRGBFusion2SMBusController/GigabyteRGBFusion2SMBusControllerDetect.cpp",
    "Controllers/GigabyteRGBFusion2USBController/GigabyteRGBFusion2USBControllerDetect.cpp",
    "Controllers/GigabyteRGBFusionController/GigabyteRGBFusionControllerDetect.cpp",
    "Controllers/GigabyteRGBFusionGPUController/GigabyteRGBFusionGPUControllerDetect.cpp",
    "Controllers/GigabyteSuperIORGBController/GigabyteSuperIORGBControllerDetect.cpp",
    "Controllers/GoveeController/GoveeControllerDetect.cpp",
    "Controllers/HIDLampArrayController/HIDLampArrayControllerDetect.cpp",
    "Controllers/HPOmen30LController/HPOmen30LControllerDetect.cpp",
    "Controllers/HPOmenLaptopController/HPOmenLaptopWMIDetect_Windows.cpp",
    "Controllers/HYTEKeyboardController/HYTEKeyboardControllerDetect.cpp",
    "Controllers/HYTEMousematController/HYTEMousematController_FreeBSD_Linux/HYTEMousematControllerDetect_FreeBSD_Linux.cpp",
    "Controllers/HYTEMousematController/HYTEMousematController_Windows_MacOS/HYTEMousematControllerDetect_Windows_MacOS.cpp",
    "Controllers/HYTENexusController/HYTENexusControllerDetect.cpp",
    "Controllers/HoltekController/HoltekA070Controller/HoltekA070ControllerDetect.cpp",
    "Controllers/HoltekController/HoltekA1E8Controller/HoltekA1E8ControllerDetect.cpp",
    "Controllers/HoltekController/HoltekA1FAController/HoltekA1FAControllerDetect.cpp",
    "Controllers/HyperXDRAMController/HyperXDRAMControllerDetect.cpp",
    "Controllers/HyperXKeyboardController/HyperXAlloyElite2Controller/HyperXAlloyElite2ControllerDetect.cpp",
    "Controllers/HyperXKeyboardController/HyperXAlloyEliteController/HyperXAlloyEliteControllerDetect.cpp",
    "Controllers/HyperXKeyboardController/HyperXAlloyFPSController/HyperXAlloyFPSControllerDetect.cpp",
    "Controllers/HyperXKeyboardController/HyperXAlloyOrigins60and65Controller/HyperXAlloyOrigins60and65ControllerDetect.cpp",
    "Controllers/HyperXKeyboardController/HyperXAlloyOriginsController/HyperXAlloyOriginsControllerDetect.cpp",
    "Controllers/HyperXKeyboardController/HyperXAlloyOriginsCoreController/HyperXAlloyOriginsCoreControllerDetect.cpp",
    "Controllers/HyperXKeyboardController/HyperXEve1800Controller/HyperXEve1800ControllerDetect.cpp",
    "Controllers/HyperXKeyboardController/HyperXOrigins2_65Controller/HyperXOrigins2_65ControllerDetect.cpp",
    "Controllers/HyperXMicrophoneController/HyperXMicrophoneControllerDetect.cpp",
    "Controllers/HyperXMicrophoneV2Controller/HyperXMicrophoneV2ControllerDetect.cpp",
    "Controllers/HyperXMouseController/HyperXMouseControllerDetect.cpp",
    "Controllers/HyperXMousematController/HyperXMousematControllerDetect.cpp",
    "Controllers/InstantMouseController/InstantMouseControllerDetect.cpp",
    "Controllers/IntelArcA770LEController/IntelArcA770LEControllerDetect.cpp",
    "Controllers/IonicoController/IonicoControllerDetect.cpp",
    "Controllers/JGINYUEInternalUSBController/JGINYUEInternalUSBControllerDetect.cpp",
    "Controllers/JGINYUEInternalUSBV2Controller/JGINYUEInternalUSBV2ControllerDetect.cpp",
    "Controllers/KasaSmartController/KasaSmartControllerDetect.cpp",
    "Controllers/KeychronKeyboardController/KeychronKeyboardControllerDetect.cpp",
    "Controllers/KingstonFuryDRAMController/KingstonFuryDRAMControllerDetect.cpp",
    "Controllers/KlipschLuminaController/KlipschLuminaControllerDetect.cpp",
    "Controllers/LEDStripController/LEDStripControllerDetect.cpp",
    "Controllers/LGMonitorController/LGMonitorControllerDetect.cpp",
    "Controllers/LIFXController/LIFXControllerDetect.cpp",
    "Controllers/LaviewTechnologyController/LaviewTechnologyDetector.cpp",
    "Controllers/LegoDimensionsToypadBaseController/LegoDimensionsToypadBaseControllerDetect.cpp",
    "Controllers/LenovoControllers/Lenovo4ZoneUSBController/Lenovo4ZoneUSBControllerDetect.cpp",
    "Controllers/LenovoControllers/LenovoLegionK500Controller/LenovoK500ControllerDetect.cpp",
    "Controllers/LenovoControllers/LenovoLegionK510Controller/LenovoK510ControllerDetect.cpp",
    "Controllers/LenovoControllers/LenovoM300Controller/LenovoM300ControllerDetect.cpp",
    "Controllers/LenovoControllers/LenovoUSBControllerDetect.cpp",
    "Controllers/LenovoMotherboardController/LenovoMotherboardControllerDetect.cpp",
    "Controllers/LexipMouseController/LexipMouseControllerDetect.cpp",
    "Controllers/LianLiController/LianLiControllerDetect.cpp",
    "Controllers/LightSaltController/LightSaltControllerDetect.cpp",
    "Controllers/LinuxLEDController/LinuxLEDControllerDetect_Linux.cpp",
    "Controllers/LogitechController/LogitechControllerDetect.cpp",
    "Controllers/LuxaforController/LuxaforControllerDetect.cpp",
    "Controllers/MNTKeyboardController/MNTKeyboardControllerDetect.cpp",
    "Controllers/MSI3ZoneController/MSI3ZoneControllerDetect.cpp",
    "Controllers/MSIClutchController/MSIClutchGM11Controller/MSIClutchControllerDetect.cpp",
    "Controllers/MSIFunctionLEDSuperIOController/MSIFunctionLEDSuperIOControllerDetect.cpp",
    "Controllers/MSIGPUController/MSIGPUController/MSIGPUControllerDetect.cpp",
    "Controllers/MSIGPUController/MSIGPUv2Controller/MSIGPUv2ControllerDetect.cpp",
    "Controllers/MSIKeyboardController/MSIKeyboard1565Controller/MSIKeyboard1565ControllerDetect.cpp",
    "Controllers/MSIKeyboardController/MSIMysticLight64Controller/MSIMysticLigh64ControllerDetect.cpp",
    "Controllers/MSILaptopController/MSILaptopControllerDetect.cpp",
    "Controllers/MSIMonitorController/MSIMonitorControllerDetect.cpp",
    "Controllers/MSIMotherboardController/MSIMotherboardControllerDetect.cpp",
    "Controllers/MSIMysticLightSMBusController/MSIMysticLightSMBusControllerDetect.cpp",
    "Controllers/MSIOptixController/MSIOptixControllerDetect.cpp",
    "Controllers/MSIRGBController/MSIRGBControllerDetect.cpp",
    "Controllers/MSIVigorController/MSIVigorControllerDetect.cpp",
    "Controllers/MadCatzCyborgController/MadCatzCyborgControllerDetect.cpp",
    "Controllers/ManliGPUController/ManliGPUControllerDetect.cpp",
    "Controllers/MarsbackM1Controller/MarsbackM1ControllerDetect.cpp",
    "Controllers/MintakaKeyboardController/MintakaKeyboardControllerDetect.cpp",
    "Controllers/MountainKeyboardController/MountainKeyboardControllerDetect.cpp",
    "Controllers/N5312AController/N5312AControllerDetect.cpp",
    "Controllers/NVIDIAIlluminationController/NVIDIAIlluminationControllerDetect_Windows_Linux.cpp",
    "Controllers/NZXTHue1Controller/NZXTHue1ControllerDetect.cpp",
    "Controllers/NZXTHue2Controller/NZXTHue2ControllerDetect.cpp",
    "Controllers/NZXTHuePlusController/NZXTHuePlusControllerDetect.cpp",
    "Controllers/NZXTKrakenController/NZXTKrakenControllerDetect.cpp",
    "Controllers/NZXTMouseController/NZXTMouseControllerDetect.cpp",
    "Controllers/NanoleafController/NanoleafControllerDetect.cpp",
    "Controllers/NollieController/NollieControllerDetect.cpp",
    "Controllers/NvidiaESAController/NvidiaESAControllerDetect.cpp",
    "Controllers/OKSController/OKSKeyboardControllerDetect.cpp",
    "Controllers/PNYARGBEpicXGPUController/PNYARGBEpicXGPUControllerDetect.cpp",
    "Controllers/PNYLovelaceGPUController/PNYLovelaceGPUControllerDetect.cpp",
    "Controllers/PalitGPUController/PalitGPUControllerDetect.cpp",
    "Controllers/PatriotViperController/PatriotViperControllerDetect.cpp",
    "Controllers/PatriotViperMouseController/PatriotViperMouseControllerDetect.cpp",
    "Controllers/PatriotViperSteelController/PatriotViperSteelControllerDetect.cpp",
    "Controllers/PhilipsHueController/PhilipsHueControllerDetect.cpp",
    "Controllers/PhilipsWizController/PhilipsWizControllerDetect.cpp",
    "Controllers/PowerColorGPUController/PowerColorGPUControllerDetect.cpp",
    "Controllers/QMKController/QMKKeychronController/QMKKeychronControllerDetect.cpp",
    "Controllers/QMKController/QMKOpenRGBController/QMKOpenRGBControllerDetect.cpp",
    "Controllers/QMKController/QMKVialRGBController/QMKVialRGBControllerDetect.cpp",
    "Controllers/RazerController/RazerControllerDetect.cpp",
    "Controllers/RealtekARGBController/RealtekARGBControllerDetect.cpp",
    "Controllers/RealtekBridgeController/RealtekBridgeControllerDetect.cpp",
    "Controllers/RedSquareKeyroxController/RedSquareKeyroxControllerDetect.cpp",
    "Controllers/RedragonController/RedragonControllerDetect.cpp",
    "Controllers/RetroidAYNController/RetroidAYNControllerDetect_Linux.cpp",
    "Controllers/RobobloqLightStripController/RobobloqLightStripControllerDetect.cpp",
    "Controllers/RoccatController/RoccatControllerDetect.cpp",
    "Controllers/RoyuanKeyboardController/RoyuanKeyboardControllerDetect.cpp",
    "Controllers/SRGBmodsController/SRGBmodsControllerDetect.cpp",
    "Controllers/SapphireGPUController/SapphireGPUControllerDetect.cpp",
    "Controllers/SayoDeviceController/SayoDeviceControllerDetect.cpp",
    "Controllers/SeagateController/SeagateControllerDetect.cpp",
    "Controllers/SinowealthController/SinowealthControllerDetect.cpp",
    "Controllers/SkydimoHIDController/SkydimoHIDControllerDetect.cpp",
    "Controllers/SkydimoSerialController/SkydimoSerialControllerDetect.cpp",
    "Controllers/SkyloongController/SkyloongControllerDetect.cpp",
    "Controllers/SonyGamepadController/SonyGamepadControllerDetect.cpp",
    "Controllers/SteelSeriesController/SteelSeriesControllerDetect.cpp",
    "Controllers/StreamDeckController/ElgatoStreamDeckControllerDetect.cpp",
    "Controllers/TForceXtreemController/TForceXtreemControllerDetect.cpp",
    "Controllers/TecknetController/TecknetControllerDetect.cpp",
    "Controllers/ThermaltakePoseidonZRGBController/ThermaltakePoseidonZRGBControllerDetect.cpp",
    "Controllers/ThermaltakeRiingController/ThermaltakeRiingControllerDetect.cpp",
    "Controllers/ThingMController/ThingMControllerDetect.cpp",
    "Controllers/ThrustmasterSolController/ThrustmasterSolControllerDetect.cpp",
    "Controllers/TrustController/TrustControllerDetect.cpp",
    "Controllers/TurtleBeachKP7Controller/TurtleBeachKP7ControllerDetect.cpp",
    "Controllers/ValkyrieKeyboardController/ValkyrieKeyboardControllerDetect.cpp",
    "Controllers/ValveSteamMachineController/ValveSteamMachineControllerDetect_Linux.cpp",
    "Controllers/ValveSteamMachineController/ValveSteamMachineControllerDetect_Windows.cpp",
    "Controllers/ViewSonicController/ViewSonicControllerDetect.cpp",
    "Controllers/WinbondGamingKeyboardController/WinbondGamingKeyboardControllerDetect.cpp",
    "Controllers/WitmodKeyboardController/WitmodKeyboardControllerDetect.cpp",
    "Controllers/WootingKeyboardController/WootingKeyboardControllerDetect.cpp",
    "Controllers/WushiController/WushiL50USBDetect.cpp",
    "Controllers/XPGSummonerKeyboardController/XPGSummonerControllerDetect.cpp",
    "Controllers/YeelightController/YeelightControllerDetect.cpp",
    "Controllers/ZETKeyboardController/ZETKeyboardControllerDetect.cpp",
    "Controllers/ZalmanZSyncController/ZalmanZSyncControllerDetect.cpp",
    "Controllers/ZotacBlackwellGPUController/ZotacBlackwellGPUControllerDetect.cpp",
    "Controllers/ZotacTuringGPUController/ZotacTuringGPUControllerDetect.cpp",
    "Controllers/ZotacV2GPUController/ZotacV2GPUControllerDetect.cpp",
];

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.as_slice() {
        [command] if command == "inventory" => inventory(false),
        [command, flag] if command == "inventory" && flag == "--require-parity" => inventory(true),
        [command, path] if command == "compare-reference" => compare_reference(Path::new(path)),
        [command] if command == "source-audit" => source_audit(false),
        [command, flag]
            if command == "source-audit" && flag == "--require-rust-only" =>
        {
            source_audit(true)
        }
        [command, options @ ..] if command == "portable" => {
            portable::package(repository_root()?, options)
        }
        [command, options @ ..] if command == "verify-portable" => portable::verify(options),
        _ => Err(format!(
            "usage: cargo xtask inventory [--require-parity]\n       cargo xtask compare-reference <OpenRGB-directory>\n       cargo xtask source-audit [--require-rust-only]\n       {}",
            portable::USAGE
        )
        .into()),
    }
}

fn repository_root() -> Result<&'static Path, Box<dyn Error>> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or_else(|| "xtask must be located beneath the repository root".into())
}

// This checks exact sets rather than accepting a rename that preserves a count.
fn compare_reference(reference: &Path) -> Result<(), Box<dyn Error>> {
    use std::collections::BTreeSet;
    let controllers = reference.join("Controllers");
    let families = immediate_directories(&controllers)?;
    let mut actual = BTreeSet::new();
    for path in families.into_iter().chain(detector_sources(&controllers)?) {
        actual.insert(
            path.strip_prefix(reference)?
                .to_str()
                .ok_or("Non-UTF-8 reference path")?
                .replace('\\', "/"),
        );
    }
    let expected: BTreeSet<_> = PORTED_FAMILIES
        .iter()
        .map(|(name, _)| format!("Controllers/{name}"))
        .chain(DETECTOR_PATHS.iter().map(|path| (*path).to_owned()))
        .collect();
    if actual != expected {
        for path in expected.difference(&actual) {
            eprintln!("Missing in reference: {path}");
        }
        for path in actual.difference(&expected) {
            eprintln!("Untracked in inventory: {path}");
        }
        return Err("Reference differs from the pinned inventory.".into());
    }
    println!(
        "Family and detector paths match {UPSTREAM_COMMIT}. File contents and device behavior are separate checks."
    );
    Ok(())
}

fn inventory(require_parity: bool) -> Result<(), Box<dyn Error>> {
    let root = repository_root()?;
    let controllers = root.join("Controllers");
    let families = immediate_directories(&controllers)?;
    let detector_sources = detector_sources(&controllers)?;
    let rust_drivers = rust_driver_packages(&root.join("crates").join("drivers"))?;

    if families.len() + PORTED_FAMILIES.len() != PINNED_CONTROLLER_FAMILIES {
        return Err(format!(
            "pinned family inventory drifted: expected {PINNED_CONTROLLER_FAMILIES}, found {} native plus {} ported",
            families.len(),
            PORTED_FAMILIES.len()
        )
        .into());
    }
    if detector_sources.len() + DETECTOR_PATHS.len() != PINNED_DETECTOR_SOURCES {
        return Err(format!(
            "pinned detector-source inventory drifted: expected {PINNED_DETECTOR_SOURCES}, found {} native plus {} ported",
            detector_sources.len(),
            DETECTOR_PATHS.len()
        )
        .into());
    }

    let family_names: std::collections::BTreeSet<_> =
        PORTED_FAMILIES.iter().map(|(name, _)| *name).collect();
    let paths: std::collections::BTreeSet<_> = DETECTOR_PATHS.iter().collect();
    if family_names.len() != PORTED_FAMILIES.len() || paths.len() != DETECTOR_PATHS.len() {
        return Err("duplicate family or detector entry in pinned inventory".into());
    }
    for path in DETECTOR_PATHS {
        let owner = path
            .strip_prefix("Controllers/")
            .and_then(|p| p.split_once('/'))
            .map(|(name, _)| name);
        if !owner.is_some_and(|name| family_names.contains(name)) {
            return Err(format!("detector has no mapped family: {path}").into());
        }
    }
    for (native_family, rust_package) in PORTED_FAMILIES {
        if controllers.join(native_family).exists() {
            return Err(format!(
                "ported family {native_family} still has a native source directory"
            )
            .into());
        }
        if !root
            .join("crates")
            .join("drivers")
            .join(rust_package)
            .join("Cargo.toml")
            .is_file()
            || !root
                .join("crates/drivers")
                .join(rust_package)
                .join("src/lib.rs")
                .is_file()
        {
            return Err(format!(
                "ported family {native_family} is missing Rust package {rust_package}"
            )
            .into());
        }
    }

    println!("OpenRGB revision: {UPSTREAM_COMMIT}");
    println!("Upstream detector paths tracked: {}", DETECTOR_PATHS.len());
    println!("Pinned upstream controller families: {PINNED_CONTROLLER_FAMILIES}");
    println!(
        "Native controller-family directories remaining: {}",
        families.len()
    );
    println!(
        "Contracted Rust controller families: {}",
        PORTED_FAMILIES.len()
    );
    println!("Pinned upstream detector source files: {PINNED_DETECTOR_SOURCES}");
    println!(
        "Native detector source files remaining: {}",
        detector_sources.len()
    );
    println!(
        "Rust driver packages currently present: {}",
        rust_drivers.len()
    );
    let progress_tenths = PORTED_FAMILIES.len() * 1_000 / PINNED_CONTROLLER_FAMILIES;
    println!(
        "Family-package progress: {}/{} ({}.{:01}%)",
        PORTED_FAMILIES.len(),
        PINNED_CONTROLLER_FAMILIES,
        progress_tenths / 10,
        progress_tenths % 10
    );

    println!(
        "Package coverage only. See docs/migration/december-2026.md for remaining behavior checks."
    );
    if require_parity && PORTED_FAMILIES.len() < PINNED_CONTROLLER_FAMILIES {
        return Err("driver parity gate is not complete; release remains blocked".into());
    }
    Ok(())
}

fn immediate_directories(path: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut directories = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            directories.push(entry.path());
        }
    }
    directories.sort();
    Ok(directories)
}

fn detector_sources(root: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    visit_files(root, &mut |path| {
        let is_cpp = path.extension().is_some_and(|extension| extension == "cpp");
        let has_detect = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| stem.contains("Detect"));
        if is_cpp && has_detect {
            found.push(path.to_path_buf());
        }
    })?;
    found.sort();
    Ok(found)
}

fn rust_driver_packages(root: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut packages = Vec::new();
    for directory in immediate_directories(root)? {
        if directory.join("Cargo.toml").is_file() {
            packages.push(directory);
        }
    }
    Ok(packages)
}

fn source_audit(require_rust_only: bool) -> Result<(), Box<dyn Error>> {
    let root = repository_root()?;
    let mut native_sources = Vec::new();
    let mut native_build_files = Vec::new();
    visit_files(root, &mut |path| {
        if is_native_source(path) {
            native_sources.push(path.to_path_buf());
        }
        if is_native_build_file(path) {
            native_build_files.push(path.to_path_buf());
        }
    })?;
    native_sources.sort();
    native_build_files.sort();

    println!(
        "C/C++/Objective-C source and header files: {}",
        native_sources.len()
    );
    println!(
        "Native or Qt build-description files: {}",
        native_build_files.len()
    );
    if native_sources.is_empty() && native_build_files.is_empty() {
        println!("Rust-only source-tree gate: PASS");
        return Ok(());
    }

    println!("Rust-only source-tree gate: BLOCKED");
    if require_rust_only {
        let examples = native_sources
            .iter()
            .chain(&native_build_files)
            .take(10)
            .map(|path| {
                path.strip_prefix(root)
                    .unwrap_or(path)
                    .display()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "native source remains; release is forbidden. First remaining paths: {examples}"
        )
        .into());
    }
    Ok(())
}

fn is_native_source(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "c" | "cc"
                    | "cpp"
                    | "cxx"
                    | "h"
                    | "hh"
                    | "hpp"
                    | "hxx"
                    | "ipp"
                    | "inl"
                    | "m"
                    | "mm"
            )
        })
}

fn is_native_build_file(path: &Path) -> bool {
    let file_name = path.file_name().and_then(|name| name.to_str());
    if file_name.is_some_and(|name| name.eq_ignore_ascii_case("CMakeLists.txt")) {
        return true;
    }
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "cmake" | "pro" | "pri" | "qbs" | "qrc" | "ui"
            )
        })
}

fn visit_files(root: &Path, visitor: &mut dyn FnMut(&Path)) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            if entry.file_name() == ".git" || entry.file_name() == "target" {
                continue;
            }
            visit_files(&path, visitor)?;
        } else {
            visitor(&path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_source_classifier_covers_c_cpp_headers_and_objective_c() {
        for path in [
            "driver.c",
            "driver.cpp",
            "driver.hpp",
            "driver.inl",
            "platform.m",
            "platform.mm",
        ] {
            assert!(is_native_source(Path::new(path)), "missed {path}");
        }
        assert!(!is_native_source(Path::new("driver.rs")));
        assert!(!is_native_source(Path::new("README.md")));
    }

    #[test]
    fn native_build_classifier_covers_cmake_and_qt() {
        for path in [
            "CMakeLists.txt",
            "package.cmake",
            "OpenRGB.pro",
            "shared.pri",
            "resources.qrc",
            "dialog.ui",
        ] {
            assert!(is_native_build_file(Path::new(path)), "missed {path}");
        }
        assert!(!is_native_build_file(Path::new("Cargo.toml")));
    }
}
