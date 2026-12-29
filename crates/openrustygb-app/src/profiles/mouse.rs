//! Versioned application extension, separate from `OpenRGB` controller snapshots.
use openrustygb_domain::{Binding, MouseSetup};
use openrustygb_protocol::Json;

pub(super) const KEY: &str = "pulsefire_haste_2_wired";

pub(super) fn token(binding: Binding) -> &'static str {
    match binding {
        Binding::Primary => "primary",
        Binding::Secondary => "secondary",
        Binding::Middle => "middle",
        Binding::Forward => "forward",
        Binding::Back => "back",
        Binding::CycleDpi => "cycle_dpi",
        Binding::DpiUp => "dpi_up",
        Binding::DpiDown => "dpi_down",
        Binding::Copy => "copy",
        Binding::Paste => "paste",
        Binding::Undo => "undo",
        Binding::Redo => "redo",
        Binding::PlayPause => "play_pause",
        Binding::Mute => "mute",
        Binding::Disabled => "disabled",
    }
}

pub(super) fn action(value: &str) -> Option<Binding> {
    std::iter::once(Binding::Primary)
        .chain(Binding::CHOICES)
        .find(|binding| token(*binding) == value)
}

pub(super) fn encode(setup: MouseSetup) -> Json {
    let dpi = setup.stages.map(|n| Json::Int(i64::from(n)));
    let actions = setup
        .bindings
        .map(|binding| Json::String(token(binding).into()));
    Json::Object(vec![
        ("version".into(), Json::Int(1)),
        ("dpi".into(), Json::Array(dpi.into())),
        (
            "count".into(),
            Json::Int(i64::try_from(setup.count).unwrap_or_default()),
        ),
        (
            "active".into(),
            Json::Int(i64::try_from(setup.active).unwrap_or_default()),
        ),
        ("polling_hz".into(), Json::Int(i64::from(setup.rate))),
        ("bindings".into(), Json::Array(actions.into())),
    ])
}

pub(super) fn decode(value: &Json) -> Result<MouseSetup, &'static str> {
    const INVALID: &str = "Invalid wired Haste 2 settings.";
    let number = |key| value.object_get(key).and_then(Json::as_int).ok_or(INVALID);
    if number("version")? != 1 {
        return Err("Unsupported wired Haste 2 profile version.");
    }
    let (Some(Json::Array(dpi)), Some(Json::Array(actions))) =
        (value.object_get("dpi"), value.object_get("bindings"))
    else {
        return Err(INVALID);
    };
    let mut setup = MouseSetup {
        count: usize::try_from(number("count")?).map_err(|_| INVALID)?,
        active: usize::try_from(number("active")?).map_err(|_| INVALID)?,
        rate: u16::try_from(number("polling_hz")?).map_err(|_| INVALID)?,
        ..MouseSetup::default()
    };
    if dpi.len() != setup.stages.len() || actions.len() != setup.bindings.len() {
        return Err(INVALID);
    }
    for (slot, entry) in setup.stages.iter_mut().zip(dpi) {
        *slot = entry
            .as_int()
            .and_then(|n| u16::try_from(n).ok())
            .ok_or(INVALID)?;
    }
    for (slot, entry) in setup.bindings.iter_mut().zip(actions) {
        *slot = entry.as_str().and_then(action).ok_or(INVALID)?;
    }
    setup.is_valid().then_some(setup).ok_or(INVALID)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrustygb_domain::{DeviceProfile, Effect, Lighting};

    #[test]
    fn complete_setup_round_trips_without_mutating_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let mut setup = MouseSetup::default();
        setup.add_stage();
        setup.set_dpi(12_450);
        setup.set_rate(4000);
        setup.bind(2, Binding::Mute);
        let lighting = Lighting {
            effect: Effect::Alternating([34, 40, 210]),
            ..Lighting::default()
        };
        let profile = DeviceProfile {
            lighting,
            mouse: Some(setup),
        };
        super::super::create(dir.path(), "Arena", profile).unwrap();
        assert!(super::super::create(dir.path(), "Arena", lighting.into()).is_err());
        assert_eq!(super::super::read(dir.path(), "Arena").unwrap(), profile);
        for binding in Binding::CHOICES {
            setup.bind(5, binding);
            assert_eq!(decode(&encode(setup)), Ok(setup));
        }
    }

    #[test]
    fn reject_malformed_values_even_in_inactive_slots() {
        let mut setup = MouseSetup::default();
        setup.bindings[0] = Binding::Disabled;
        assert!(decode(&encode(setup)).is_err());
        setup = MouseSetup::default();
        setup.stages[4] = 220;
        assert!(decode(&encode(setup)).is_err());
        for (key, invalid) in [
            ("version", Json::Int(2)),
            ("active", Json::Int(4)),
            ("count", Json::Int(-1)),
            ("count", Json::Int(6)),
            ("polling_hz", Json::Int(999)),
            ("dpi", Json::Array(vec![])),
            (
                "bindings",
                Json::Array(vec![Json::String("unknown".into()); 6]),
            ),
        ] {
            let Json::Object(mut entries) = encode(MouseSetup::default()) else {
                unreachable!()
            };
            entries.iter_mut().find(|item| item.0 == key).unwrap().1 = invalid;
            assert!(decode(&Json::Object(entries)).is_err(), "{key}");
        }
    }
}
