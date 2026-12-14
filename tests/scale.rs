//! Runs the launcher with a pretend `wlr-randr` and greeter, and checks the scale it sets.
use std::{env, fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn scale_fits_the_screen() {
    let dir = env::temp_dir().join(format!("adamite-scale-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let wlr_randr = "#!/bin/sh\n[ $# = 0 ] && echo \"$SCREEN\" || echo \"$@\"\n";
    for (name, script) in [
        ("wlr-randr", wlr_randr),
        ("adamite-greeter", "#!/bin/sh\necho greeter\n"),
    ] {
        fs::write(dir.join(name), script).unwrap();
        fs::set_permissions(dir.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", dir.display(), env::var("PATH").unwrap());
    for (size, mode, scale) in [
        ("155x87", "1920x1080", Some(2)),  // 7 inches
        ("340x190", "1920x1080", None),    // a laptop
        ("597x336", "3840x2160", None),    // 27 inches
        ("344x194", "3840x2160", Some(2)), // a 4K laptop
        ("155x87", "1280x720", None),      // too few pixels to scale
        ("160x90", "3840x2160", None),     // a shape, not a size
        ("0x0", "1920x1080", None),
    ] {
        let screen = format!(
            "eDP-1 \"A screen\"\n  Physical size: {size} mm\n  Enabled: yes\n  Modes:\n    \
             640x480 px, 60.0 Hz\n    {mode} px, 120.0 Hz (preferred, current)\n  Scale: 1.0"
        );
        let out = Command::new("sh")
            .arg("data/adamite-greeter-session")
            .env("PATH", &path)
            .env("SCREEN", screen)
            .output()
            .unwrap();
        let set = scale.map_or(String::new(), |s| format!("--output eDP-1 --scale {s}\n"));
        let out = String::from_utf8(out.stdout).unwrap();
        assert_eq!(out, set + "greeter\n", "{size} mm, {mode}");
    }
    fs::remove_dir_all(dir).unwrap();
}
