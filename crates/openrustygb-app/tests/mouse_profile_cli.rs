//! Separate processes with isolated configuration and no HID operations.
use std::process::Command;

#[test]
fn local_mouse_profile_survives_restarts_and_keeps_the_original_lighting() {
    let root = tempfile::tempdir().unwrap();
    let run = |args: &[&str], success: bool| {
        let output = Command::new(env!("CARGO_BIN_EXE_openrustygb"))
            .env("OPENRUSTYGB_CONFIG_DIR", root.path())
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            output.status.success(),
            success,
            "{args:?} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    run(
        &[
            "save-lighting-profile",
            "Desk",
            "FF8800",
            "alternating",
            "0800FE",
            "81",
            "2550",
        ],
        true,
    );
    run(
        &[
            "save-mouse-profile",
            "FPS",
            "Desk",
            "400,850,1600",
            "2",
            "4000",
            "3=mute",
            "6=cycle_dpi",
        ],
        true,
    );
    let shown = run(&["show-mouse-profile", "FPS"], true);
    assert!(
        shown.contains("850 DPI")
            && shown.contains("4000 Hz")
            && shown.contains("3 Wheel click = mute")
    );
    assert_eq!(
        run(&["show-lighting-profile", "FPS"], true),
        run(&["show-lighting-profile", "Desk"], true)
    );
    run(&["show-mouse-profile", "Desk"], false);
    for invalid in ["1=mute", "7=back", "4=primary", "4=run", "0=copy"] {
        run(
            &[
                "save-mouse-profile",
                "Invalid",
                "FPS",
                "400",
                "1",
                "125",
                invalid,
            ],
            false,
        );
    }
    for bad in ["400,", "250,26050", "200,300,400,500,600,700", "455"] {
        run(
            &["save-mouse-profile", "Invalid", "FPS", bad, "1", "125"],
            false,
        );
    }
    run(
        &["save-mouse-profile", "Invalid", "FPS", "400", "2", "125"],
        false,
    );
    run(
        &["save-mouse-profile", "Invalid", "FPS", "400", "1", "123"],
        false,
    );
    run(
        &["save-mouse-profile", "FPS", "Desk", "800", "1", "1000"],
        false,
    );
    assert_eq!(run(&["show-mouse-profile", "FPS"], true), shown);
    assert_eq!(run(&["list-profiles"], true).lines().count(), 2);
}
