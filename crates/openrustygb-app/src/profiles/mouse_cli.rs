//! Inspection and create-only editing of local profiles. No device discovery.
use super::{load_profile, mouse, save_profile};
use openrustygb_domain::{Binding, MouseSetup};

pub(crate) const USAGE: &str = "Local wired Haste 2 drafts (no hardware access)
  openrustygb show-mouse-profile NAME
  openrustygb save-mouse-profile NAME FROM_PROFILE DPI_LIST ACTIVE_STAGE HZ [BUTTON=ACTION ...]
  DPI_LIST uses commas. Stages and buttons are numbered from 1. Button 1 is reserved.";

pub(crate) fn dispatch(args: &[String]) -> Option<Result<(), String>> {
    match args.first()?.as_str() {
        "show-mouse-profile" => Some(match &args[1..] {
            [name] => show(name),
            _ => Err(USAGE.into()),
        }),
        "save-mouse-profile" => Some(save(&args[1..])),
        _ => None,
    }
}

fn show(name: &str) -> Result<(), String> {
    let setup = load_profile(name)?
        .mouse
        .ok_or("This profile contains lighting only.")?;
    println!("Wired Haste 2 · local draft only");
    println!(
        "{} DPI · stage {} of {} · {} Hz",
        setup.dpi(),
        setup.active + 1,
        setup.count,
        setup.rate
    );
    println!("DPI stages {:?}", &setup.stages[..setup.count]);
    for (i, button) in MouseSetup::BUTTONS.iter().enumerate() {
        println!("{} {button} = {}", i + 1, mouse::token(setup.bindings[i]));
    }
    Ok(())
}

fn save(args: &[String]) -> Result<(), String> {
    let [name, source, stages, active, hz, assignments @ ..] = args else {
        return Err(USAGE.into());
    };
    let mut profile = load_profile(source)?;
    let mut setup = profile.mouse.unwrap_or_default();
    setup.count = 0;
    for value in stages.split(',') {
        let slot = setup
            .stages
            .get_mut(setup.count)
            .ok_or("Use at most five DPI stages.")?;
        *slot = value
            .parse()
            .map_err(|_| "Expected comma-separated DPI values.")?;
        setup.count += 1;
    }
    setup.active = active
        .parse::<usize>()
        .ok()
        .and_then(|n| n.checked_sub(1))
        .ok_or("Stage numbers start at 1.")?;
    setup.rate = hz.parse().map_err(|_| "Expected a polling rate in Hz.")?;
    if !setup.is_valid() {
        return Err("Use DPI from 200 to 26000 in steps of 50, a listed stage, and 125, 250, 500, 1000, 2000, 4000 or 8000 Hz.".into());
    }
    let mut seen = [false; 6];
    for arg in assignments {
        let (button, value) = arg.split_once('=').ok_or(USAGE)?;
        let index = button
            .parse::<usize>()
            .ok()
            .filter(|n| (2..=6).contains(n))
            .ok_or("Choose a button from 2 to 6. Left click is reserved.")?
            - 1;
        if std::mem::replace(&mut seen[index], true) {
            return Err("Specify each button only once.".into());
        }
        let action = mouse::action(value)
            .filter(|action| *action != Binding::Primary)
            .ok_or("Unknown or reserved button assignment.")?;
        setup.bind(index, action);
    }
    profile.mouse = Some(setup);
    save_profile(name, profile)?;
    println!("Saved a new local profile. No device was changed.");
    Ok(())
}
