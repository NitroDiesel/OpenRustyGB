# Hardware coverage

The [December pin](december-2026.md) has 2,275 registration records after
expanding the Wooting variants. The custom NVIDIA illumination detector
also contains 39 explicit PCI board entries. The resulting 2,314 upstream
entries have 2,063 distinct labels. OpenRustyGB adds a local wired HyperX
Pulsefire Haste 2 entry, bringing **Inventory → Catalog** to 2,315 rows.
Aliases, operating systems, alternate interfaces and protocol variants can
all describe the same product.

## What the checks cover

| Source | Entries | Offline evidence |
| --- | ---: | --- |
| HID with fixed IDs | 1,251 | Exact vendor and product plus all declared interface, usage page and usage constraints. The local mouse is tested separately from the upstream count. |
| HID wildcard | 8 | Class and vendor rules are listed. They never identify an arbitrary product by ID. |
| PCI and subsystem IDs | 976 | All four IDs checked against Rust drivers. Includes 937 SMBus registrations and 39 NVIDIA API rows. A PCI identity alone cannot authorize bus access. |
| USB serial | 13 | All vendor and product pairs checked against Rust drivers. Includes separate Nollie OS3 and Plus frame tests. |
| DRAM and I²C | 20 | Ten JEDEC and ten bus registrations. Device identification can require further bus queries. |
| Custom and dynamic | 46 | Discovery entry points. Models can depend on network replies, system information, user configuration or connected firmware. |

The Windows fixture runs 1,216 fixed HID cases including the local mouse
and one Klipsch exclusion rule. Two dedicated entries use the Aura USB
driver's device kinds. Another 16 use family-specific descriptors kept
outside the older output paths. Tests check for missing selectors, conflicting routes and incorrect
matches on neighboring USB collections. MSI GE68HX keyboard and lightbar
have model-gated identification and offline packet plans. They are excluded
from the A18 command path. An empty restriction field does
not certify control support. See the [driver ledger](ported-families.md)
for per-family limits.

## Dedicated lighting controls

These 18 registrations have single-color CLI commands tested with simulated
reports. They have no physical test results. Run `openrustygb plan-lighting
VID PID RRGGBB` offline to inspect the operation, then use `openrustygb
set-lighting FLAG VID PID RRGGBB` only if you accept the described change.
Use hexadecimal IDs. Each command requires one matching collection per role.

**CLI / direct** requires `--confirm-reversible-write`. A color can remain
visible after the command exits. **CLI / may save** requires
`--confirm-persistent-write` every time, including when retention is uncertain.
An interrupted sequence can leave partial changes. There is no automatic
rollback of onboard settings.

| Model | Flag category | Behavior and limits |
| --- | --- | --- |
| Alienware AW3226Q | May save | Sets the logo and power light together. |
| ASUS ROG Omni Receiver | Direct | Needs an already exposed HID LampArray. Never switches receiver firmware mode. |
| ASUS ROG Strix LC III | Direct | Sets four LEDs in one frame. |
| Cooler Master CK351, CK721, CK721 LINE, MK721 | May save | Seven wired and receiver registrations. Reads the active profile before setting static mode and color. Stops if the profile is unknown. |
| Ducky One Series RGB | May save | Stops animation and enters live paint. Attempts to leave on an incomplete reply. |
| EVision 320F:5055 and KeebMonkey WK870 | Direct | Checks firmware capacity before sending the appropriate 79-key or 82-key map. |
| Motospeed V70 | May save | Replaces all eight shared palette entries and updates active profile lighting. Skips unchanged blocks and verifies written profiles. Supports profile indices 0 through 3. |
| Lenovo Legion K500 | May save | Static mode saves automatically. |
| NZXT Kraken 2024 Plus | May save | Requires a recognized fan topology of 1 to 40 LEDs and checks the response. |
| Roccat Kone XTD and Vulcan II Mini | Direct | Attempts to release direct control after three seconds or a transfer failure. The Mini requires unique control and LED collections with the same nonempty serial number and firmware revision. Platforms that omit the serial cannot use this route. |

Thirteen experimental MSI registrations retain the upstream opt-in guard.
Operating-system guards remain visible in the catalog. Actual permissions,
transport availability, firmware, secondary endpoints, product strings,
zone layouts and write behavior require separate checks. A runtime-detected
model does not necessarily have its own registration row.

## Reproduce without connecting a device

From a local copy of OpenRGB at the exact December revision, compare the
registration data, then run the independent Rust checks.

```sh
cargo xtask hardware-catalog /path/to/OpenRGB
cargo xtask inventory --require-parity
cargo test --locked -p openrustygb --test hardware_catalog
cargo test --locked -p openrustygb-domain hardware
```

The [importer](../../xtask/src/hardware.rs) reads the registration macros,
shared constants and source conditions used at the pin. The build includes
only the resulting [data](../../crates/openrustygb-domain/src/hardware.tsv).
Use `--write` when deliberately refreshing the table. Review changes in
IDs, addresses and conditions before updating the digest in the importer.
The ordinary inventory gate needs no external checkout.

Use `list-hardware` for name searches. For `match-hid`, supply vendor ID,
product ID, decimal interface, usage page and usage. For `match-pci`,
supply vendor, device, subsystem vendor and subsystem device. All fields
except the interface are hexadecimal. Neither command enumerates hardware.

## Reports from device owners

Include the app version, OS, model, connection type, firmware if known,
and the relevant catalog row. Omit serial numbers, device paths and personal
folder names. State whether the app identified the device, which controls
were available, and what you actually saw. If you already tried a temporary
preview, mention whether input still worked and what happened when it ended.
No profile save, firmware change or experimental bus write is needed.
