//! Disposable ARM64 guest transport driver. No production launcher.
//! Owns a single pair of namespaces, under a caller-held fixture lock.
use crate::network::fixture_rules;
use crate::{
    enrollment::App, network::NetworkGrant, network_backend::SessionDriver, network_lifecycle::Step,
};
use std::{
    fs,
    io::{self, Write},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const CLIENT: &str = "rea-driver-client";
const SERVER: &str = "rea-driver-server";

fn run(args: &[&str], input: Option<&str>) -> io::Result<String> {
    let mut child = Command::new("/usr/bin/timeout")
        .args(["-k", "2", "8", "/usr/sbin/ip"])
        .args(args)
        .env_clear()
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .env("LC_ALL", "C")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(data) = input {
        let result = child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(data.as_bytes());
        if let Err(error) = result {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    }
    let result = child.wait_with_output()?;
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr[..result.stderr.len().min(1024)]);
        return Err(io::Error::other(format!("ip {args:?}: {}", stderr.trim())));
    }
    if result.stdout.len() > 65536 {
        return Err(io::Error::other("fixture networking output too large"));
    }
    String::from_utf8(result.stdout).map_err(io::Error::other)
}

/// Verify the actual fixed fixture child after it joins the client namespace.
pub fn client_process_verified(pid: u32, uid: &str, gid: &str) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let status = fs::read_to_string(format!("/proc/{pid}/status"))?;
    let field = |key: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .map(str::trim)
    };
    let ids = format!("{uid}\t{uid}\t{uid}\t{uid}");
    let gids = format!("{gid}\t{gid}\t{gid}\t{gid}");
    let actual = fs::metadata(format!("/proc/{pid}/ns/net"))?;
    let expected = fs::metadata(format!("/run/netns/{CLIENT}"))?;
    let group = fs::read_to_string(format!("/proc/{pid}/cgroup"))?;
    let owner_group = fs::read_to_string("/proc/self/cgroup")?;
    Ok(field("Uid:") == Some(ids.as_str())
        && field("Gid:") == Some(gids.as_str())
        && field("Groups:") == Some("")
        && field("NoNewPrivs:") == Some("1")
        && ["CapEff:", "CapBnd:", "CapPrm:", "CapInh:", "CapAmb:"]
            .iter()
            .all(|key| {
                field(key)
                    .is_some_and(|value| !value.is_empty() && value.bytes().all(|b| b == b'0'))
            })
        && actual.ino() == expected.ino()
        && actual.dev() == expected.dev()
        && group == owner_group)
}

pub struct FixtureTransport {
    client: bool,
    server: bool,
    linked: bool,
    secured: bool,
    probe: Option<Child>,
    identity: Option<App>,
}

impl FixtureTransport {
    /// Only for the offline, test-only PID 1 guest. No host network mutation.
    pub fn new() -> io::Result<Self> {
        if std::env::consts::ARCH != "aarch64"
            || unsafe { libc::geteuid() } != 0
            || !fs::read_to_string("/etc/os-release")?
                .lines()
                .any(|s| s == "ID=rea-mobile")
            || !fs::read_to_string("/proc/cmdline")?
                .split_whitespace()
                .any(|s| s == "rea.network-fixture=1")
            || !run(&["netns", "list"], None)?.trim().is_empty()
            || run(&["-o", "link", "show"], None)?.lines().count() != 1
            || !run(&["-4", "route", "show", "table", "main"], None)?
                .trim()
                .is_empty()
            || !run(&["-6", "route", "show", "default"], None)?
                .trim()
                .is_empty()
        {
            return Err(io::Error::other("offline fixture guest required"));
        }
        Ok(Self {
            client: false,
            server: false,
            linked: false,
            secured: false,
            probe: None,
            identity: None,
        })
    }

    pub fn prepare(&mut self) -> io::Result<()> {
        if self.client || self.server {
            return Err(io::Error::other("transport already prepared"));
        }
        // The constructor established an empty namespace set and the caller
        // holds the fixture lock. Record intent before a command may mutate.
        self.client = true;
        run(&["netns", "add", CLIENT], None)?;
        self.server = true;
        run(&["netns", "add", SERVER], None)?;
        self.linked = true;
        run(
            &[
                "-n",
                CLIENT,
                "link",
                "add",
                "rea-client",
                "type",
                "veth",
                "peer",
                "name",
                "rea-server",
                "netns",
                SERVER,
            ],
            None,
        )?;
        run(
            &[
                "-n",
                CLIENT,
                "address",
                "add",
                "10.77.20.1/24",
                "dev",
                "rea-client",
            ],
            None,
        )?;
        run(
            &[
                "-n",
                SERVER,
                "address",
                "add",
                "10.77.20.2/24",
                "dev",
                "rea-server",
            ],
            None,
        )?;
        self.verify_down()
    }

    fn exists(name: &str) -> io::Result<bool> {
        let listing = run(&["netns", "list"], None)?;
        Ok(listing
            .lines()
            .any(|line| line.split_whitespace().next() == Some(name)))
    }

    fn verify_down(&self) -> io::Result<()> {
        let output = run(&["-n", CLIENT, "-o", "link", "show", "up"], None)?;
        if !output.trim().is_empty() {
            return Err(io::Error::other("client interface not isolated"));
        }
        Ok(())
    }

    /// Install only compiler-generated rules, while disconnected.
    pub fn secure(&mut self, app: &App, grant: &NetworkGrant) -> io::Result<()> {
        if !self.linked
            || self.secured
            || !grant.valid()
            || &grant.enrollment != app
            || grant.destination.octets() != [10, 77, 20, 2]
            || grant.port != 8443
        {
            return Err(io::Error::other("invalid transport authorization"));
        }
        self.verify_down()?;
        let rules = fixture_rules(app, Some(app.uid), Some(grant));
        run(
            &["netns", "exec", CLIENT, "/usr/sbin/nft", "-f", "-"],
            Some(&rules),
        )?;
        let table = run(
            &[
                "netns",
                "exec",
                CLIENT,
                "/usr/sbin/nft",
                "list",
                "table",
                "inet",
                "rea_app",
            ],
            None,
        )?;
        if table.matches("policy drop;").count() != 3 {
            return Err(io::Error::other("default deny not observed"));
        }
        let server_rules = "table inet rea_fixture {\n chain input { type filter hook input priority 0; policy drop; ip saddr 10.77.20.1 tcp dport 8443 ct state { new, established } accept; }\n chain output { type filter hook output priority 0; policy drop; ip daddr 10.77.20.1 tcp sport 8443 ct state established accept; }\n chain forward { type filter hook forward priority 0; policy drop; }\n}\n";
        run(
            &["netns", "exec", SERVER, "/usr/sbin/nft", "-f", "-"],
            Some(server_rules),
        )?;
        let server_table = run(
            &[
                "netns",
                "exec",
                SERVER,
                "/usr/sbin/nft",
                "list",
                "table",
                "inet",
                "rea_fixture",
            ],
            None,
        )?;
        if server_table.matches("policy drop;").count() != 3 {
            return Err(io::Error::other("server default deny not observed"));
        }
        self.identity = Some(app.clone());
        self.secured = true;
        Ok(())
    }

    pub fn enable(&mut self) -> io::Result<()> {
        if !self.secured {
            return Err(io::Error::other("firewall required before activation"));
        }
        run(&["-n", SERVER, "link", "set", "rea-server", "up"], None)?;
        run(&["-n", CLIENT, "link", "set", "rea-client", "up"], None)?;
        if !run(&["-n", CLIENT, "route", "show", "default"], None)?
            .trim()
            .is_empty()
        {
            return Err(io::Error::other("unexpected default route"));
        }
        Ok(())
    }

    /// Remove both allow chains atomically; the independent disconnect
    /// path remains available if the firewall operation fails.
    pub fn block(&mut self) -> io::Result<()> {
        self.secured = false;
        self.identity = None;
        if !self.client || !Self::exists(CLIENT)? {
            return Ok(());
        }
        let rules = run(
            &["netns", "exec", CLIENT, "/usr/sbin/nft", "list", "tables"],
            None,
        )?;
        if rules.trim().is_empty() {
            return self.disconnect();
        }
        if rules.trim() != "table inet rea_app" {
            return Err(io::Error::other("unexpected client firewall tables"));
        }
        run(
            &["netns", "exec", CLIENT, "/usr/sbin/nft", "-f", "-"],
            Some("flush chain inet rea_app input\nflush chain inet rea_app output\n"),
        )?;
        let table = run(
            &[
                "netns",
                "exec",
                CLIENT,
                "/usr/sbin/nft",
                "list",
                "table",
                "inet",
                "rea_app",
            ],
            None,
        )?;
        if table.matches("policy drop;").count() != 3 || table.contains("accept") {
            return Err(io::Error::other("deny-only firewall not observed"));
        }
        Ok(())
    }

    pub fn disconnect(&mut self) -> io::Result<()> {
        self.secured = false;
        self.identity = None;
        if self.client && Self::exists(CLIENT)? {
            // If link creation failed midway, inspect the namespace before
            // attempting to address an interface that may not exist.
            let interfaces = run(&["-n", CLIENT, "-o", "link", "show"], None)?;
            if interfaces.lines().any(|line| {
                line.split_whitespace()
                    .nth(1)
                    .is_some_and(|name| name == "rea-client:" || name.starts_with("rea-client@"))
            }) {
                run(&["-n", CLIENT, "link", "set", "rea-client", "down"], None)?;
            }
            self.verify_down()?;
        }
        Ok(())
    }

    /// Start a fixed, non-forking test process, not arbitrary application code.
    /// This is a fixture identity probe only; the production launcher is unchanged.
    pub fn start_probe(&mut self, app: &App) -> io::Result<()> {
        if !self.secured || self.probe.is_some() || self.identity.as_ref() != Some(app) {
            return Err(io::Error::other("invalid probe state"));
        }
        let uid = app.uid.to_string();
        let account = format!("rea-app-{}", app.id);
        let record = Command::new("/usr/bin/getent")
            .args(["passwd", &account])
            .env_clear()
            .output()?;
        let record = String::from_utf8(record.stdout).map_err(io::Error::other)?;
        let fields: Vec<_> = record.trim_end().split(':').collect();
        if fields.len() != 7 || fields[0] != account || fields[2] != uid {
            return Err(io::Error::other("invalid enrolled Unix account"));
        }
        let gid: u32 = fields[3].parse().map_err(io::Error::other)?;
        if gid == 0 || gid == u32::MAX {
            return Err(io::Error::other("invalid enrolled primary group"));
        }
        let gid = gid.to_string();
        let child = Command::new("/usr/sbin/ip")
            .args([
                "netns",
                "exec",
                CLIENT,
                "/usr/bin/setpriv",
                "--reuid",
                &uid,
                "--regid",
                &gid,
                "--clear-groups",
                "--bounding-set=-all",
                "--inh-caps=-all",
                "--ambient-caps=-all",
                "--no-new-privs",
                "/usr/bin/sleep",
                "60",
            ])
            .env_clear()
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        self.probe = Some(child);
        let deadline = Instant::now() + Duration::from_secs(3);
        let child = self.probe.as_mut().expect("owned probe");
        let pid = child.id();
        while Instant::now() < deadline {
            if child.try_wait()?.is_some() {
                return Err(io::Error::other("probe exited during setup"));
            }
            if client_process_verified(pid, &uid, &gid).unwrap_or(false) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(25));
        }
        Err(io::Error::other("probe identity verification timed out"))
    }

    pub fn stop_probe(&mut self) -> io::Result<()> {
        if let Some(child) = self.probe.as_mut() {
            if child.try_wait()?.is_none() {
                child.kill()?;
                child.wait()?;
            }
            self.probe = None;
        }
        Ok(())
    }

    /// Caller must stop and reap any additional fixture processes before cleanup.
    pub fn cleanup(&mut self) -> io::Result<()> {
        self.disconnect()?;
        self.stop_probe()?;
        if self.client && Self::exists(CLIENT)? {
            if !run(&["netns", "pids", CLIENT], None)?.trim().is_empty() {
                return Err(io::Error::other("client namespace still has processes"));
            }
            run(&["netns", "del", CLIENT], None)?;
        }
        self.client = false;
        self.linked = false;
        if self.server && Self::exists(SERVER)? {
            if !run(&["netns", "pids", SERVER], None)?.trim().is_empty() {
                return Err(io::Error::other("server namespace still has processes"));
            }
            run(&["netns", "del", SERVER], None)?;
        }
        self.server = false;
        if !run(&["netns", "list"], None)?.trim().is_empty()
            || run(&["-o", "link", "show"], None)?.lines().count() != 1
        {
            return Err(io::Error::other("fixture resources remain"));
        }
        Ok(())
    }
}

impl Drop for FixtureTransport {
    fn drop(&mut self) {
        // Best effort only. Never report verified closure from Drop.
        // Independent process stop is attempted even if isolation fails.
        if self.client || self.server || self.probe.is_some() {
            let _ = self.disconnect();
            let _ = self.stop_probe();
            let _ = self.cleanup();
        }
    }
}

/// Fixed test session, bound to one immutable enrollment and endpoint.
/// Construct and operate only under the exclusive fixture and enrollment locks.
pub struct FixtureSession {
    transport: FixtureTransport,
    grant: NetworkGrant,
}

impl FixtureSession {
    pub fn new(grant: NetworkGrant) -> io::Result<Self> {
        if !grant.valid() || grant.destination.octets() != [10, 77, 20, 2] || grant.port != 8443 {
            return Err(io::Error::other("unsupported fixture grant"));
        }
        Ok(Self {
            transport: FixtureTransport::new()?,
            grant,
        })
    }
}

impl SessionDriver for FixtureSession {
    fn execute(&mut self, step: Step, rules: Option<&str>) -> io::Result<()> {
        if step == Step::InstallFirewall {
            let expected = fixture_rules(
                &self.grant.enrollment,
                Some(self.grant.enrollment.uid),
                Some(&self.grant),
            );
            if rules != Some(expected.as_str()) {
                return Err(io::Error::other("unexpected compiled policy"));
            }
        } else if rules.is_some() {
            return Err(io::Error::other("unexpected policy argument"));
        }
        match step {
            Step::PrepareDisconnected => self.transport.prepare(),
            Step::InstallFirewall => self.transport.secure(&self.grant.enrollment, &self.grant),
            Step::EnableLink => self.transport.enable(),
            Step::LaunchUnprivileged => self.transport.start_probe(&self.grant.enrollment),
            Step::BlockTraffic => self.transport.block(),
            Step::DisableLink => self.transport.disconnect(),
            Step::StopProcess => self.transport.stop_probe(),
            Step::RemoveResources => self.transport.cleanup(),
        }
    }

    fn disconnect(&mut self) -> io::Result<()> {
        self.transport.disconnect()
    }

    fn stop(&mut self) -> io::Result<()> {
        self.transport.stop_probe()
    }
}
