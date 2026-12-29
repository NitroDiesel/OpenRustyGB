//! Exercise the shared file store through fresh CLI processes, without hardware.
use std::process::Command;

#[test]
fn native_profile_location_survives_restart_and_spaces_in_the_home_path() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("Test User");
    let appdata = home.join("AppData/Roaming");
    let xdg = home.join("Custom Config");
    let run = |args: &[&str], config: &std::path::Path| {
        let result = Command::new(env!("CARGO_BIN_EXE_openrustygb"))
            .env_remove("OPENRUSTYGB_CONFIG_DIR")
            .env("HOME", &home)
            .env("APPDATA", &appdata)
            .env("XDG_CONFIG_HOME", config)
            .current_dir(root.path())
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        String::from_utf8(result.stdout).unwrap()
    };
    let base = if cfg!(windows) {
        appdata.clone()
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        xdg.clone()
    };
    run(&["save-color-profile", "Desk", "123ABC"], &xdg);
    assert!(base.join("OpenRustyGB/profiles/Desk.json").is_file());
    assert_eq!(run(&["show-color-profile", "Desk"], &xdg).trim(), "#123ABC");
    #[cfg(target_os = "linux")]
    {
        // The XDG spec requires ignoring a relative config home.
        run(
            &["save-color-profile", "Fallback", "010203"],
            std::path::Path::new("relative"),
        );
        assert!(
            home.join(".config/OpenRustyGB/profiles/Fallback.json")
                .is_file()
        );
        assert!(!root.path().join("relative").exists());
    }
}

#[test]
fn lighting_persists_and_invalid_settings_never_create_a_profile() {
    let root = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_openrustygb"))
            .env("OPENRUSTYGB_CONFIG_DIR", root.path())
            .args(args)
            .output()
            .unwrap()
    };
    for (mode, brightness, period) in [
        ("breathe", "101", "1500"),
        ("solid", "50", "0"),
        ("missing", "100", "2000"),
        ("alternating", "85", "4000"),
    ] {
        assert!(
            !run(&[
                "save-lighting-profile",
                "Night",
                "ABCD01",
                mode,
                brightness,
                period
            ])
            .status
            .success()
        );
    }
    assert!(!root.path().join("profiles").exists());
    assert!(
        run(&[
            "save-lighting-profile",
            "Night",
            "ABCD01",
            "breathe",
            "47",
            "1800"
        ])
        .status
        .success()
    );
    let display = run(&["show-lighting-profile", "Night"]);
    assert!(display.status.success());
    assert_eq!(
        String::from_utf8(display.stdout).unwrap().trim(),
        "#ABCD01 breathe 47% 1800 ms"
    );
    assert!(!run(&["preview-profile", "Night"]).status.success());
    for mode in ["solid", "spectrum", "alternating"] {
        let saved = run(&[
            "save-lighting-profile",
            "Aurora",
            "00E5CF",
            mode,
            "AC7AFF",
            "85",
            "4000",
        ]);
        assert_eq!(saved.status.success(), mode == "alternating");
    }
    let display = run(&["show-lighting-profile", "Aurora"]);
    assert_eq!(
        String::from_utf8(display.stdout).unwrap().trim(),
        "#00E5CF alternating #AC7AFF 85% 4000 ms"
    );
    let base = run(&["show-color-profile", "Aurora"]);
    assert_eq!(String::from_utf8(base.stdout).unwrap().trim(), "#00E5CF");
}

#[test]
fn profiles_survive_restart_and_concurrent_creators_cannot_replace_a_color() {
    let root = tempfile::tempdir().unwrap();
    let command = |args: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_openrustygb"));
        cmd.env("OPENRUSTYGB_CONFIG_DIR", root.path())
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        cmd
    };
    let list = || {
        let output = command(&["list-profiles"]).output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    assert_eq!(list(), "");
    assert!(!root.path().join("profiles").exists());
    let colors = ["02345A", "B004E0"];
    let children = colors.map(|color| {
        command(&["save-color-profile", "Desk light", color])
            .spawn()
            .unwrap()
    });
    let results = children.map(|child| child.wait_with_output().unwrap());
    let success = results.each_ref().map(|output| output.status.success());
    assert_ne!(success[0], success[1], "{results:?}");
    assert_eq!(list().trim(), "Desk light");
    let saved = command(&["show-color-profile", "Desk light"])
        .output()
        .unwrap();
    assert!(saved.status.success());
    let winner = if success[0] { colors[0] } else { colors[1] };
    assert_eq!(
        String::from_utf8(saved.stdout).unwrap().trim(),
        format!("#{winner}")
    );
    assert_eq!(root.path().join("profiles").read_dir().unwrap().count(), 1);
}
