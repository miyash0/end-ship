use assert_cmd::Command;

#[test]
fn service_install_print_shows_a_systemd_unit() {
    let t = tempfile::tempdir().unwrap();
    let out = Command::cargo_bin("end-ship-gateway")
        .unwrap()
        .args(["--data-dir"])
        .arg(t.path().join("my data"))
        .args([
            "service",
            "install",
            "--print",
            "--platform",
            "linux",
            "--run-as",
            "minecraft",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("[Service]"), "{s}");
    assert!(s.contains("User=minecraft"), "{s}");
    assert!(
        s.contains(&format!(
            "--data-dir \"{}\" serve",
            t.path().join("my data").display()
        )),
        "{s}"
    );
    assert!(s.contains("WantedBy=multi-user.target"));
}

#[test]
fn service_install_print_for_launchd_and_windows() {
    let out = Command::cargo_bin("end-ship-gateway")
        .unwrap()
        .args([
            "--data-dir",
            "/d",
            "service",
            "install",
            "--print",
            "--platform",
            "macos",
        ])
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("<key>ProgramArguments</key>")
            && s.contains("<string>serve</string>")
            && s.contains("<string>/d</string>"),
        "{s}"
    );
    let out = Command::cargo_bin("end-ship-gateway")
        .unwrap()
        .args([
            "--data-dir",
            "C:\\d",
            "service",
            "install",
            "--print",
            "--platform",
            "windows",
        ])
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("<BootTrigger>") && s.contains("serve"), "{s}");
}

#[test]
fn system_unit_pins_the_data_dir_and_escapes_dollars() {
    let out = Command::cargo_bin("end-ship-gateway")
        .unwrap()
        .args([
            "--data-dir",
            "/srv/$gw",
            "service",
            "install",
            "--print",
            "--platform",
            "linux",
            "--run-as",
            "mc",
        ])
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("Environment=\"END_SHIP_GATEWAY_DATA_DIR=/srv/$$gw\""),
        "{s}"
    );
    assert!(s.contains("--data-dir \"/srv/$$gw\""), "{s}");
}

#[test]
fn windows_task_has_no_time_limit_and_restarts() {
    let out = Command::cargo_bin("end-ship-gateway")
        .unwrap()
        .args([
            "--data-dir",
            "C:\\d\\",
            "service",
            "install",
            "--print",
            "--platform",
            "windows",
        ])
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>")
            && s.contains("<RestartOnFailure>")
            && s.contains("<BootTrigger>"),
        "{s}"
    );
    assert!(
        s.contains("C:\\d&quot; serve"),
        "trailing backslash trimmed: {s}"
    );
}

#[test]
fn macos_system_install_is_a_launch_daemon_with_a_user() {
    let out = Command::cargo_bin("end-ship-gateway")
        .unwrap()
        .args([
            "--data-dir",
            "/d",
            "service",
            "install",
            "--print",
            "--platform",
            "macos",
            "--run-as",
            "mc",
        ])
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("<key>UserName</key>") && s.contains("<string>mc</string>"),
        "{s}"
    );
}
