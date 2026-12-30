use std::{fs, process::Command, time::SystemTime};

#[test]
fn robot_position_is_applied_before_world_objects() {
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let source =
        std::env::temp_dir().join(format!("karol-world-{}-{nonce}.karol", std::process::id()));
    fs::write(&source, "\u{feff}Schritt").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_potoo-robot-karol"))
        .arg(&source)
        .args(["--cuboid", "1", "1", "--robot", "2", "2", "east"])
        .output()
        .unwrap();
    let collision = Command::new(env!("CARGO_BIN_EXE_potoo-robot-karol"))
        .arg(&source)
        .args(["--cuboid", "2", "2", "--robot", "2", "2", "east"])
        .output()
        .unwrap();
    fs::remove_file(source).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!collision.status.success());
}
