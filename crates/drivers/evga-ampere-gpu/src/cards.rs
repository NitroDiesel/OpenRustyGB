//! PCI rows for EVGA Ampere. Every row uses address `0x2D`.

use super::PciCard;

const fn card(name: &'static str, device: u16, subdevice: u16) -> PciCard {
    PciCard {
        name,
        device,
        subdevice,
    }
}

/// Sixty `REGISTER_I2C_PCI_DETECTOR` rows.
pub const CARDS: [PciCard; 60] = [
    card("EVGA GeForce RTX 3060 Ti FTW3 Gaming", 0x2486, 0x3665),
    card("EVGA GeForce RTX 3060 Ti FTW3 Ultra", 0x2486, 0x3667),
    card("EVGA GeForce RTX 3060 Ti FTW3 Ultra LHR", 0x2489, 0x4667),
    card(
        "EVGA GeForce RTX 3060 Ti FTW3 Ultra Gaming LHR",
        0x2489,
        0x4567,
    ),
    card("EVGA GeForce RTX 3070 Black Gaming", 0x2484, 0x3751),
    card("EVGA GeForce RTX 3070 XC3 Gaming", 0x2484, 0x3753),
    card("EVGA GeForce RTX 3070 XC3 Ultra", 0x2484, 0x3755),
    card("EVGA GeForce RTX 3070 XC3 Ultra LHR", 0x2488, 0x4755),
    card("EVGA GeForce RTX 3070 XC3 Ultra Gaming", 0x2488, 0x4455),
    card("EVGA GeForce RTX 3070 FTW3 Ultra", 0x2484, 0x3767),
    card("EVGA GeForce RTX 3070 FTW3 Ultra LHR", 0x2488, 0x4767),
    card("EVGA GeForce RTX 3070 FTW3 Ultra LHR", 0x2488, 0x4467),
    card("EVGA GeForce RTX 3070 Ti XC3 Gaming", 0x2482, 0x3783),
    card("EVGA GeForce RTX 3070 Ti XC3 Ultra", 0x2482, 0x3785),
    card("EVGA GeForce RTX 3070 Ti XC3 Ultra v2", 0x2482, 0x3485),
    card("EVGA GeForce RTX 3070 Ti FTW3 Ultra", 0x2482, 0x3797),
    card("EVGA GeForce RTX 3070 Ti FTW3 Ultra v2", 0x2482, 0x3497),
    card("EVGA GeForce RTX 3080 XC3 Black", 0x2206, 0x3881),
    card("EVGA GeForce RTX 3080 XC3 Black LHR", 0x2216, 0x4881),
    card("EVGA GeForce RTX 3080 XC3 Gaming", 0x2206, 0x3883),
    card("EVGA GeForce RTX 3080 XC3 Gaming LHR", 0x2216, 0x4883),
    card("EVGA GeForce RTX 3080 XC3 Ultra", 0x2206, 0x3885),
    card("EVGA GeForce RTX 3080 XC3 Ultra LHR", 0x2216, 0x4885),
    card("EVGA GeForce RTX 3080 XC3 Ultra Hybrid", 0x2206, 0x3888),
    card("EVGA GeForce RTX 3080 XC3 Ultra Hybrid LHR", 0x2216, 0x4888),
    card(
        "EVGA GeForce RTX 3080 XC3 Ultra Hydro Copper",
        0x2206,
        0x3889,
    ),
    card("EVGA GeForce RTX 3080 FTW3 Gaming", 0x2206, 0x3895),
    card("EVGA GeForce RTX 3080 FTW3 Ultra", 0x2206, 0x3897),
    card("EVGA GeForce RTX 3080 FTW3 Ultra v2 LHR", 0x2216, 0x4297),
    card("EVGA GeForce RTX 3080 FTW3 Ultra LHR", 0x2216, 0x4897),
    card("EVGA GeForce RTX 3080 FTW3 Ultra Hybrid", 0x2206, 0x3898),
    card(
        "EVGA GeForce RTX 3080 FTW3 Ultra Hybrid LHR",
        0x2216,
        0x4898,
    ),
    card(
        "EVGA GeForce RTX 3080 FTW3 Ultra Hybrid Gaming LHR",
        0x220A,
        0x4878,
    ),
    card(
        "EVGA GeForce RTX 3080 FTW3 Ultra Hydro Copper",
        0x2206,
        0x3899,
    ),
    card("EVGA GeForce RTX 3080 XC3 Ultra 12G", 0x220A, 0x4865),
    card("EVGA GeForce RTX 3080 FTW3 Ultra 12GB", 0x220A, 0x4877),
    card(
        "EVGA GeForce RTX 3080 FTW3 Ultra Hydro Copper 12G",
        0x220A,
        0x4879,
    ),
    card("EVGA GeForce RTX 3080 Ti XC3 Gaming", 0x2208, 0x3953),
    card("EVGA GeForce RTX 3080 Ti XC3 Ultra Gaming", 0x2208, 0x3955),
    card("EVGA GeForce RTX 3080 Ti XC3 Gaming Hybrid", 0x2208, 0x3958),
    card(
        "EVGA GeForce RTX 3080 Ti XC3 Gaming Hydro Copper",
        0x2208,
        0x3959,
    ),
    card("EVGA GeForce RTX 3080 Ti FTW3 Ultra", 0x2208, 0x3967),
    card("EVGA GeForce RTX 3080 Ti FTW3 Ultra Hybrid", 0x2208, 0x3968),
    card(
        "EVGA GeForce RTX 3080 Ti FTW3 Ultra Hydro Copper",
        0x2208,
        0x3969,
    ),
    card("EVGA GeForce RTX 3090 XC3 Black", 0x2204, 0x3971),
    card("EVGA GeForce RTX 3090 XC3 Gaming", 0x2204, 0x3973),
    card("EVGA GeForce RTX 3090 XC3 Ultra", 0x2204, 0x3975),
    card("EVGA GeForce RTX 3090 XC3 Ultra Hybrid", 0x2204, 0x3978),
    card(
        "EVGA GeForce RTX 3090 XC3 Ultra Hydro Copper",
        0x2204,
        0x3979,
    ),
    card("EVGA GeForce RTX 3090 FTW3 Ultra", 0x2204, 0x3987),
    card("EVGA GeForce RTX 3090 FTW3 Ultra v2", 0x2204, 0x3982),
    card("EVGA GeForce RTX 3090 FTW3 Ultra v3", 0x2204, 0x3387),
    card("EVGA GeForce RTX 3090 FTW3 Ultra Hybrid", 0x2204, 0x3988),
    card(
        "EVGA GeForce RTX 3090 FTW3 Ultra Hydro Copper",
        0x2204,
        0x3989,
    ),
    card("EVGA GeForce RTX 3090 K|NGP|N Hybrid", 0x2204, 0x3998),
    card("EVGA GeForce RTX 3090 K|NGP|N Hydro Copper", 0x2204, 0x3999),
    card("EVGA GeForce RTX 3090 Ti FTW3 Black Gaming", 0x2203, 0x4981),
    card("EVGA GeForce RTX 3090 Ti FTW3 Gaming", 0x2203, 0x4983),
    card("EVGA GeForce RTX 3090 Ti FTW3 Ultra Gaming", 0x2203, 0x4985),
    card(
        "EVGA GeForce RTX 3090 Ti FTW3 Ultra Hybrid Gaming",
        0x2203,
        0x4988,
    ),
];
