//! Test-only rules emitter. Never installed in the guest or exposed via IPC.
use rea_policy::{
    enrollment::App,
    network::{NetworkAction, NetworkGrant, fixture_rules},
};
use std::net::Ipv4Addr;

fn main() -> Result<(), &'static str> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [mode, uid] = args.as_slice() else {
        return Err("usage: network_fixture_rules allow|stale|missing UID");
    };
    let uid: u32 = uid.parse().map_err(|_| "invalid fixture UID")?;
    if !(1000..60000).contains(&uid) {
        return Err("UID outside fixture range");
    }
    let app = App {
        id: "reader".into(),
        uid,
        generation: "a".repeat(32),
    };
    let mut grant = NetworkGrant {
        enrollment: app.clone(),
        destination: Ipv4Addr::new(10, 77, 20, 2),
        port: 8443,
        action: NetworkAction::ConnectTcp,
    };
    let grant = match mode.as_str() {
        "allow" => Some(&grant),
        "stale" => {
            grant.enrollment.generation = "b".repeat(32);
            Some(&grant)
        }
        "missing" => None,
        _ => return Err("unknown fixture mode"),
    };
    print!("{}", fixture_rules(&app, Some(uid), grant));
    Ok(())
}
