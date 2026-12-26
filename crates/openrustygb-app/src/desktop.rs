use std::collections::BTreeSet;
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
        devices: inventory.map(|list| list.products).unwrap_or_default(),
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
            load: profiles::load_lighting,
            save: profiles::save,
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

// A product can expose many HID collections. These are display groups, never
// endpoint selectors. Keep serial numbers and OS device paths out of the model.
fn inventory_labels(endpoints: &[HidEndpointInfo]) -> Vec<String> {
    let mut groups = BTreeSet::new();
    for endpoint in endpoints {
        let name = endpoint
            .product
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let name = if name.is_empty() { "HID device" } else { &name };
        let label = format!(
            "{name}  {:04X}:{:04X}",
            endpoint.vendor_id, endpoint.product_id
        );
        groups.insert(label);
    }
    groups.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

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
