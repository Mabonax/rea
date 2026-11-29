//! Disposable ARM64 guest transport driver. No production launcher.
//! Owns a single pair of namespaces, under a caller-held fixture lock.
use crate::network::fixture_rules;
use crate::{enrollment::App, network::NetworkGrant};
use std::{
    fs,
    io::{self, Write},
    process::{Command, Stdio},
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
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(data) = input {
        let result = child.stdin.take().expect("piped stdin").write_all(data.as_bytes());
        if let Err(error) = result {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    }
    let result = child.wait_with_output()?;
    if !result.status.success() || result.stdout.len() > 65536 {
        return Err(io::Error::other("fixture networking command failed"));
    }
    String::from_utf8(result.stdout).map_err(io::Error::other)
}

pub struct FixtureTransport {
    client: bool,
    server: bool,
    linked: bool,
    secured: bool,
}

impl FixtureTransport {
    /// Only for the offline, test-only PID 1 guest. No host network mutation.
    pub fn new() -> io::Result<Self> {
        if std::env::consts::ARCH != "aarch64"
            || unsafe { libc::geteuid() } != 0
            || !fs::read_to_string("/etc/os-release")?.lines().any(|s| s == "ID=rea-mobile")
            || !fs::read_to_string("/proc/cmdline")?.split_whitespace().any(|s| s == "rea.network-fixture=1")
            || !run(&["netns", "list"], None)?.trim().is_empty()
            || run(&["-o", "link", "show"], None)?.lines().count() != 1
            || !run(&["-4", "route", "show", "table", "main"], None)?.trim().is_empty()
            || !run(&["-6", "route", "show", "default"], None)?.trim().is_empty()
        {
            return Err(io::Error::other("offline fixture guest required"));
        }
        Ok(Self { client: false, server: false, linked: false, secured: false })
    }

    pub fn prepare(&mut self) -> io::Result<()> {
        if self.client || self.server {
            return Err(io::Error::other("transport already prepared"));
        }
        run(&["netns", "add", CLIENT], None)?;
        self.client = true;
        run(&["netns", "add", SERVER], None)?;
        self.server = true;
        run(&["-n", CLIENT, "link", "add", "rea-client", "type", "veth", "peer", "name", "rea-server", "netns", SERVER], None)?;
        self.linked = true;
        run(&["-n", CLIENT, "address", "add", "10.77.20.1/24", "dev", "rea-client"], None)?;
        run(&["-n", SERVER, "address", "add", "10.77.20.2/24", "dev", "rea-server"], None)?;
        self.verify_down()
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
        if !self.linked || self.secured || !grant.valid() || &grant.enrollment != app {
            return Err(io::Error::other("invalid transport authorization"));
        }
        self.verify_down()?;
        let rules = fixture_rules(app, Some(app.uid), Some(grant));
        run(&["netns", "exec", CLIENT, "/usr/sbin/nft", "-f", "-"], Some(&rules))?;
        let table = run(&["netns", "exec", CLIENT, "/usr/sbin/nft", "list", "table", "inet", "rea_app"], None)?;
        if table.matches("policy drop;").count() != 3 {
            return Err(io::Error::other("default deny not observed"));
        }
        self.secured = true;
        Ok(())
    }

    pub fn enable(&mut self) -> io::Result<()> {
        if !self.secured {
            return Err(io::Error::other("firewall required before activation"));
        }
        run(&["-n", SERVER, "link", "set", "rea-server", "up"], None)?;
        run(&["-n", CLIENT, "link", "set", "rea-client", "up"], None)?;
        if !run(&["-n", CLIENT, "route", "show", "default"], None)?.trim().is_empty() {
            return Err(io::Error::other("unexpected default route"));
        }
        Ok(())
    }

    pub fn disconnect(&mut self) -> io::Result<()> {
        self.secured = false;
        if self.linked {
            run(&["-n", CLIENT, "link", "set", "rea-client", "down"], None)?;
            self.verify_down()?;
        }
        Ok(())
    }

    /// Caller must stop and reap all fixture processes before removing namespaces.
    pub fn cleanup(&mut self) -> io::Result<()> {
        self.disconnect()?;
        if self.client {
            run(&["netns", "del", CLIENT], None)?;
            self.client = false;
            self.linked = false;
        }
        if self.server {
            run(&["netns", "del", SERVER], None)?;
            self.server = false;
        }
        if !run(&["netns", "list"], None)?.trim().is_empty()
            || run(&["-o", "link", "show"], None)?.lines().count() != 1
        {
            return Err(io::Error::other("fixture resources remain"));
        }
        Ok(())
    }
}
