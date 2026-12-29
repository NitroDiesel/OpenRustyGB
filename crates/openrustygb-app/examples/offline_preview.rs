//! A standalone desktop demo. This binary has no device or disk profile callbacks.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use openrustygb_domain::{DeviceProfile, Effect, Lighting, MouseSetup};
use openrustygb_ui::{ProfileStore, run_offline_preview};
use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

const EMBER: Lighting = Lighting {
    color: [255, 90, 31],
    brightness: 85,
    period_ms: 4000,
    effect: Effect::Alternating([255, 194, 71]),
};

static PROFILES: LazyLock<Mutex<BTreeMap<String, DeviceProfile>>> = LazyLock::new(|| {
    Mutex::new(BTreeMap::from([
        (
            "Ember".into(),
            DeviceProfile {
                lighting: EMBER,
                mouse: Some(MouseSetup::default()),
            },
        ),
        ("Orchid".into(), Lighting::solid([173, 92, 255]).into()),
        (
            "Arctic".into(),
            Lighting {
                color: [75, 195, 255],
                brightness: 90,
                period_ms: 2500,
                effect: Effect::Breathe,
            }
            .into(),
        ),
    ]))
});

fn store() -> ProfileStore {
    ProfileStore {
        list: || {
            Ok(PROFILES
                .lock()
                .map_err(|_| "Profiles unavailable")?
                .keys()
                .cloned()
                .collect())
        },
        load: |name| {
            PROFILES
                .lock()
                .map_err(|_| "Profiles unavailable")?
                .get(name)
                .copied()
                .ok_or_else(|| "Profile missing".to_owned())
        },
        save: |name, lighting| {
            openrustygb_domain::validate_profile_name(name)?;
            let mut profiles = PROFILES.lock().map_err(|_| "Profiles unavailable")?;
            let folded = name.to_lowercase();
            if profiles.keys().any(|key| key.to_lowercase() == folded) {
                return Err("This name is already taken".into());
            }
            profiles.insert(name.to_owned(), lighting);
            Ok(())
        },
    }
}

fn main() -> std::io::Result<()> {
    run_offline_preview(EMBER, store())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_profiles_are_create_only_and_keep_both_colors() {
        let profiles = store();
        (profiles.save)("Night", EMBER.into()).unwrap();
        assert!((profiles.save)("night", Lighting::default().into()).is_err());
        assert_eq!((profiles.load)("Night").unwrap(), EMBER.into());
        assert!(
            (profiles.list)()
                .unwrap()
                .iter()
                .any(|name| name == "Night")
        );
    }
}
