use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::Path;
use std::sync::Mutex;

use openrustygb_domain::Lighting;
use openrustygb_driver_api::HidEndpointInfo;
use openrustygb_transport_hid::HidInventory;
use openrustygb_ui::{DeviceList, ProfileStore, ShellModel, run_desktop};

use super::{Haste2Mode, profiles, unique_haste2, write_lighting};

// The desktop has one window. Keep its last unique endpoint in the app so
// a hot swap cannot redirect a preview and no device paths reach the UI.
static LISTED_WHEEL: Mutex<Option<HidEndpointInfo>> = Mutex::new(None);

/// Finder starts the executable inside the bundle without CLI arguments.
/// Allow a renamed or translocated bundle, but keep the standalone CLI's probe.
#[cfg(any(target_os = "macos", test))]
pub(super) fn bundle_launch(exe: &Path, args: &[String]) -> bool {
    let finder = matches!(args, [arg] if arg.strip_prefix("-psn_").is_some_and(|id|
        id.split_once('_').is_some_and(|(hi, lo)| [hi, lo].iter().all(|part|
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())))));
    (args.is_empty() || finder)
        && exe.ends_with("Contents/MacOS/openrustygb")
        && exe
            .ancestors()
            .nth(3)
            .and_then(Path::extension)
            .is_some_and(|ext| ext == "app")
}

pub(super) fn launch(plugin_directory: Option<&Path>) -> Result<(), Box<dyn Error>> {
    let inventory = list_products();
    if let Err(error) = &inventory {
        eprintln!("HID inventory unavailable: {error}");
    }
    let model = ShellModel {
        inventory_failed: inventory.is_err(),
        wheel_available: inventory.as_ref().is_ok_and(|list| list.wheel_available),
        devices: inventory.map_or_else(|_| Vec::new(), |list| list.products),
        plugins: Vec::new(),
        refused: Vec::new(),
    };
    run_desktop(
        model,
        plugin_directory.map(Path::to_path_buf),
        list_products,
        Some(preview_wheel),
        ProfileStore {
            list: profiles::list,
            load: profiles::load_profile,
            save: profiles::save_profile,
        },
    )?;
    Ok(())
}

/// Read-only enumeration for startup and for the Refresh button.
fn list_products() -> Result<DeviceList, String> {
    let inventory = HidInventory::enumerate();
    let endpoint = inventory
        .as_ref()
        .ok()
        .and_then(|all| unique_haste2(all, None).ok());
    *LISTED_WHEEL.lock().map_err(|_| "Device list unavailable")? = endpoint.cloned();
    Ok(DeviceList {
        wheel_available: endpoint.is_some(),
        products: inventory_labels(inventory.as_deref().map_err(ToString::to_string)?),
    })
}

fn preview_wheel(light: Lighting) -> Result<(), String> {
    let listed = LISTED_WHEEL
        .lock()
        .map_err(|_| "Device list unavailable")?
        .clone()
        .ok_or("Refresh the device list to find one Haste 2.")?;
    write_lighting(light, Haste2Mode::Preview, Some(&listed))
        .map(|_| ())
        .map_err(|error| error.to_string())
}

// Reuse the drivers' descriptor checks. A label never grants device access.
fn detector_name(endpoint: &HidEndpointInfo) -> Option<&'static str> {
    use openrustygb_driver_wooting_keyboard as wooting;

    if openrustygb_driver_hyperx_pulsefire_haste2::matches(endpoint) {
        return Some("HyperX Pulsefire Haste 2");
    }
    if matches!(endpoint.vendor_id, wooting::OLD_VID | wooting::NEW_VID)
        && let Some(model) = wooting::claim(endpoint)
    {
        return Some(model.name);
    }
    openrustygb_driver_razer::match_detector(endpoint)
        .map(|m| m.name)
        .or_else(|| openrustygb_driver_steelseries::match_detector(endpoint).map(|m| m.name))
        .or_else(|| openrustygb_driver_asus_aura_usb::match_detector(endpoint).map(|m| m.name))
        .or_else(|| openrustygb_driver_corsair_peripheral_v2::match_model(endpoint).map(|m| m.name))
        .or_else(|| openrustygb_driver_corsair_peripheral::match_model(endpoint).map(|m| m.name))
        .or_else(|| openrustygb_driver_hyperx_keyboard::match_model(endpoint).map(|m| m.name))
        .or_else(|| openrustygb_driver_hyperx_mouse::match_model(endpoint).map(|m| m.name))
        .or_else(|| super::recognition::identify(endpoint).map(|(_, name)| name))
        .or_else(|| catalog_label(endpoint))
}

fn catalog_label(endpoint: &HidEndpointInfo) -> Option<&'static str> {
    let mut rows = openrustygb_domain::hardware::hid_candidates(
        endpoint.vendor_id,
        endpoint.product_id,
        endpoint.interface_number,
        endpoint.usage_page,
        endpoint.usage,
    )
    .filter(|row| row.applies_here());
    let first = rows.next()?;
    // Never override stricter collection checks in the family-specific matchers.
    if first.dedicated_lighting()
        || matches!(
            first.driver,
            "wooting-keyboard"
                | "razer"
                | "steelseries"
                | "asus-aura-usb"
                | "corsair-peripheral"
                | "corsair-peripheral-v2"
                | "hyperx-keyboard"
                | "hyperx-mouse"
                | "hyperx-pulsefire-haste2"
        )
    {
        return None;
    }
    rows.all(|other| other.name == first.name && other.driver == first.driver)
        .then_some(first.name)
}

// A product can expose many HID collections. These are display groups, never
// endpoint selectors. Keep serial numbers and OS device paths out of the model.
fn inventory_labels(endpoints: &[HidEndpointInfo]) -> Vec<String> {
    let mut groups = BTreeMap::new();
    for endpoint in endpoints {
        let name = endpoint
            .product
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let key = (name, endpoint.vendor_id, endpoint.product_id);
        let labels = groups.entry(key).or_insert_with(BTreeSet::new);
        if let Some(model) = detector_name(endpoint) {
            labels.insert(model);
        }
    }
    groups
        .into_iter()
        .map(|((name, vid, pid), labels)| {
            let generic = name.is_empty()
                || [
                    "HID device",
                    "USB Input Device",
                    "USB Keyboard",
                    "USB Mouse",
                ]
                .iter()
                .any(|generic| name.eq_ignore_ascii_case(generic));
            let display = if generic && labels.len() == 1 {
                labels.first().copied().unwrap_or("HID device")
            } else if name.is_empty() {
                "HID device"
            } else {
                &name
            };
            format!("{display}  {vid:04X}:{pid:04X}")
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn unnamed_collections_use_driver_labels_only_for_a_full_match() {
        use openrustygb_driver_wooting_keyboard as wooting;
        let mut keyboard = HidEndpointInfo::new(
            Arc::from(&b"private-path"[..]),
            wooting::OLD_VID,
            wooting::ONE_LEGACY_PID,
            0,
            wooting::CONFIG_USAGE_PAGE_V2,
            0,
            None,
            None,
            None,
        );
        let label = wooting::claim(&keyboard).unwrap().name;
        let mut other = keyboard.clone();
        other.usage_page = 1;
        assert_eq!(
            inventory_labels(std::slice::from_ref(&other)),
            ["HID device  03EB:FF01"]
        );
        assert_eq!(
            inventory_labels(&[other, keyboard.clone()]),
            [format!("{label}  03EB:FF01")]
        );
        let row = openrustygb_driver_razer::DETECTORS[0];
        keyboard.vendor_id = row.vendor;
        keyboard.product_id = row.product;
        keyboard.interface_number = row.interface.unwrap_or_default();
        keyboard.usage_page = row.usage_page.unwrap_or_default();
        keyboard.usage = row.usage.unwrap_or_default();
        assert_eq!(detector_name(&keyboard), Some(row.name));
    }

    #[test]
    fn finder_opens_the_desktop_without_swallowing_cli_commands() {
        let bundled = Path::new("/Volumes/Test/Renamed copy.app/Contents/MacOS/openrustygb");
        assert!(bundle_launch(bundled, &[]));
        assert!(bundle_launch(bundled, &["-psn_0_12345".into()]));
        for arg in ["--help", "--server", "probe-haste2", "-psn_x", "-psn__0"] {
            assert!(!bundle_launch(bundled, &[arg.into()]));
        }
        assert!(!bundle_launch(
            bundled,
            &["-psn_0_1".into(), "--server".into()]
        ));
        for path in [
            "/usr/local/bin/openrustygb",
            "/tmp/Contents/MacOS/openrustygb",
            "copy.app/openrustygb",
        ] {
            assert!(!bundle_launch(Path::new(path), &[]));
        }
    }

    #[test]
    fn inventory_groups_collections_without_disclosing_endpoint_identifiers() {
        let mouse = HidEndpointInfo::new(
            Arc::from(&b"private-path"[..]),
            0x03f0,
            0x0b97,
            2,
            0xff90,
            0xff00,
            None,
            Some(Arc::from(" Mouse\n  model ")),
            Some(Arc::from("private-serial")),
        );
        let mut other = mouse.clone();
        other.interface_number = 1;
        other.usage_page = 1;
        let mut unnamed = mouse.clone();
        unnamed.product = None;
        unnamed.product_id = 1;
        assert_eq!(
            inventory_labels(&[mouse, other, unnamed]),
            ["HID device  03F0:0001", "Mouse model  03F0:0B97"]
        );
    }

    #[test]
    fn preview_refuses_a_replacement_or_an_ambiguous_match_after_refresh() {
        let listed = HidEndpointInfo::new(
            Arc::from(&b"path"[..]),
            0x03f0,
            0x0b97,
            2,
            0xff90,
            0xff00,
            None,
            None,
            Some(Arc::from("first")),
        );
        let mut other = listed.clone();
        other.serial_number = Some(Arc::from("second"));
        let current = std::slice::from_ref(&listed);
        assert_eq!(unique_haste2(current, Some(&listed)), Ok(&listed));
        assert!(unique_haste2(&[], Some(&listed)).is_err());
        assert!(unique_haste2(current, Some(&other)).is_err());
        assert!(unique_haste2(&[listed.clone(), other], Some(&listed)).is_err());
    }
}
