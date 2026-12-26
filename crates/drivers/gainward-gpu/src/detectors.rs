//! PCI rows from `GainwardGPUControllerDetect.cpp`.
//!
//! Address `0x08` is protocol v1. Address `0x49` is protocol v2.
//! Identity is not part of this table.

/// One Gainward GPU PCI row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    /// Product name.
    pub name: &'static str,
    /// PCI vendor.
    pub vendor: u16,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem vendor.
    pub subsystem_vendor: u16,
    /// PCI subsystem device.
    pub subsystem_device: u16,
    /// `SMBus` address.
    pub address: u8,
}

/// Shipped detector rows, in native registration order.
pub static DETECTORS: &[Detector] = &[
    Detector {
        name: "Gainward GeForce GTX 1080 Phoenix",
        vendor: 0x10DE,
        device: 0x1B80,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0x1B80,
        address: 0x08,
    },
    Detector {
        name: "Gainward GeForce GTX 1080 Ti Phoenix",
        vendor: 0x10DE,
        device: 0x1B06,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0x1B06,
        address: 0x08,
    },
    Detector {
        name: "Gainward GeForce GTX 1660 SUPER Ghost",
        vendor: 0x10DE,
        device: 0x21C4,
        subsystem_vendor: 0x10DE,
        subsystem_device: 0x21C4,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 2070 SUPER Phantom",
        vendor: 0x10DE,
        device: 0x1E84,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0x1E84,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 2080 Phoenix GS",
        vendor: 0x10DE,
        device: 0x1E82,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0x1E87,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 3060 Pegasus 12G",
        vendor: 0x10DE,
        device: 0x2503,
        subsystem_vendor: 0x10DE,
        subsystem_device: 0x2503,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 3070 Phantom",
        vendor: 0x10DE,
        device: 0x2484,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0xF279,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 3070 Phoenix",
        vendor: 0x10DE,
        device: 0x2484,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0x2484,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 3070 Ti Phoenix",
        vendor: 0x10DE,
        device: 0x2482,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0x2482,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 3080 Phoenix",
        vendor: 0x10DE,
        device: 0x2206,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0x2206,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 3080 Ti Phoenix",
        vendor: 0x10DE,
        device: 0x2208,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0x2208,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 3090 Phoenix",
        vendor: 0x10DE,
        device: 0x2204,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0x2204,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 3090 Ti Phantom",
        vendor: 0x10DE,
        device: 0x2203,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0xF295,
        address: 0x49,
    },
    Detector {
        name: "Gainward GeForce RTX 4080 Phantom GS",
        vendor: 0x10DE,
        device: 0x2704,
        subsystem_vendor: 0x10B0,
        subsystem_device: 0xF297,
        address: 0x49,
    },
];
