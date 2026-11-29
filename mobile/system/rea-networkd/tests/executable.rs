use serde_json::Value;
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const BIN: &str = env!("CARGO_BIN_EXE_rea-networkd");

#[test]
fn version_and_config_commands_and_production_mode_refusal() {
    let version = Command::new(BIN).arg("--version").output().unwrap();
    assert!(version.status.success());
    assert!(
        String::from_utf8(version.stdout)
            .unwrap()
            .starts_with("rea-networkd ")
    );
    assert!(
        Command::new(BIN)
            .arg("--check-config")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(
        Command::new(BIN)
            .arg("--production")
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
    let failure = Command::new(BIN)
        .args(["--check-config", "--config", "/dev/null"])
        .output()
        .unwrap();
    assert_eq!(failure.status.code(), Some(1));
    assert!(
        String::from_utf8(failure.stderr)
            .unwrap()
            .contains("invalid daemon configuration")
    );
}

#[test]
fn executable_emits_readiness_and_graceful_shutdown_events() {
    let mut child = Command::new(BIN)
        .arg("--offline")
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stderr = child.stderr.take().unwrap();
    let (ready_tx, ready_rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        BufReader::new(stderr)
            .lines()
            .map(|line| {
                let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
                assert_eq!(row["component"], "rea-networkd");
                assert_eq!(row["event_schema"], 1);
                let event = row["event_id"].as_str().unwrap().to_owned();
                if event == "service.ready_offline" {
                    let _ = ready_tx.send(());
                }
                event
            })
            .collect::<Vec<_>>()
    });
    let ready = ready_rx.recv_timeout(Duration::from_secs(5)).is_ok();
    if ready {
        // This PID still belongs to the direct child, which has not been reaped.
        assert_eq!(
            unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) },
            0
        );
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if !ready || Instant::now() >= deadline {
            child.kill().unwrap();
            break child.wait().unwrap();
        }
        thread::sleep(Duration::from_millis(10));
    };
    let events = reader.join().unwrap();
    assert!(ready && status.success(), "{status}: {events:?}");
    assert_eq!(events.first().unwrap(), "service.initializing");
    assert_eq!(events.last().unwrap(), "service.stopped");
}
