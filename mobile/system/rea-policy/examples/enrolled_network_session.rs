//! Disposable guest acceptance only: actual registry records, fixed probe.
use rea_policy::{
    enrollment::Enrollments,
    network_backend::{RegistryBackend, SessionDriver},
    network_fixture_driver::{FixtureSession, client_process_verified},
    network_lifecycle::Step,
    network_registry::NetworkRegistry,
    network_supervisor::{Outcome, Supervisor},
};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

fn lock(path: &Path) -> io::Result<std::fs::File> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(file)
}

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn primary_gid(uid: u32) -> io::Result<String> {
    let output = Command::new("/usr/bin/getent")
        .args(["passwd", &uid.to_string()])
        .env_clear()
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other("enrolled account missing"));
    }
    let record = String::from_utf8(output.stdout).map_err(io::Error::other)?;
    let fields: Vec<_> = record.trim_end().split(':').collect();
    if fields.len() != 7 || fields[2].parse::<u32>().ok() != Some(uid) {
        return Err(io::Error::other("invalid enrolled account"));
    }
    let gid: u32 = fields[3].parse().map_err(io::Error::other)?;
    if gid == 0 || gid == u32::MAX {
        return Err(io::Error::other("invalid primary group"));
    }
    Ok(gid.to_string())
}

fn packet_test(reader: u32, other: u32) -> io::Result<Server> {
    let mut server = Server(
        Command::new("/usr/sbin/ip")
            .args(["netns", "exec", "rea-driver-server", "/usr/bin/python3", "-u", "-c",
                "import socket\nwith socket.socket() as s:\n s.bind(('10.77.20.2',8443))\n s.listen(4)\n print('ready',flush=True)\n while True:\n  c,_=s.accept()\n  with c:\n   c.sendall(b'rea-enrolled')\n   c.settimeout(30)\n   try:\n    while True:\n     data=c.recv(64)\n     if not data: break\n     c.sendall(data)\n   except (TimeoutError,ConnectionError): pass"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()?,
    );
    let mut ready = false;
    for _ in 0..30 {
        if server.0.try_wait()?.is_some() {
            return Err(io::Error::other("fixture server exited"));
        }
        let result = Command::new("/usr/bin/timeout")
            .args([
                "3",
                "/usr/sbin/ip",
                "netns",
                "exec",
                "rea-driver-server",
                "/usr/bin/ss",
                "-H",
                "-ltn",
                "sport = :8443",
            ])
            .env_clear()
            .output()?;
        if result.status.success() && !result.stdout.is_empty() {
            ready = true;
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    if !ready {
        return Err(io::Error::other("fixture server not listening"));
    }
    for (uid, expectation) in [(reader, "allow"), (other, "deny")] {
        let gid = primary_gid(uid)?;
        let uid = uid.to_string();
        let status = Command::new("/usr/bin/timeout")
            .args(["-k", "2", "8", "/usr/sbin/ip", "netns", "exec",
                "rea-driver-client", "/usr/bin/setpriv", "--reuid", &uid,
                "--regid", &gid, "--clear-groups", "--bounding-set=-all",
                "--inh-caps=-all", "--ambient-caps=-all", "--no-new-privs",
                "/usr/bin/python3", "-c",
                "import os,socket,sys\nassert os.getuid()==int(sys.argv[1]) and os.geteuid()==os.getuid() and not os.getgroups()\ntry:\n with socket.create_connection(('10.77.20.2',8443),timeout=2) as s:\n  assert sys.argv[2]=='allow' and s.recv(64)==b'rea-enrolled'\nexcept TimeoutError:\n assert sys.argv[2]=='deny'",
                &uid, expectation])
            .env_clear()
            .status()?;
        if !status.success() {
            return Err(io::Error::other("enrolled packet probe failed"));
        }
    }
    Ok(server)
}

// Test-only decorator: inspect the firewall boundary before link-down.
// The helper stays alive across BlockTraffic and is reaped before cleanup.
struct CheckedSession {
    inner: FixtureSession,
    reader: u32,
    other: u32,
    server: Option<Server>,
    client: Option<Server>,
    verified: std::rc::Rc<std::cell::Cell<bool>>,
    crash: bool,
}

impl CheckedSession {
    fn start_packets(&mut self) -> io::Result<()> {
        self.server = Some(packet_test(self.reader, self.other)?);
        let gid = primary_gid(self.reader)?;
        let uid = self.reader.to_string();
        let child = Command::new("/usr/sbin/ip")
            .args(["netns", "exec", "rea-driver-client", "/usr/bin/setpriv",
                "--reuid", &uid, "--regid", &gid, "--clear-groups",
                "--bounding-set=-all", "--inh-caps=-all", "--ambient-caps=-all",
                "--no-new-privs", "/usr/bin/python3", "-u", "-c",
                "import socket,sys,select\nwith socket.create_connection(('10.77.20.2',8443),timeout=2) as s:\n assert s.recv(64)==b'rea-enrolled'\n s.sendall(b'before')\n assert s.recv(64)==b'before'\n print('ready',flush=True)\n assert select.select([sys.stdin],[],[],30)[0]\n assert sys.stdin.readline().strip()=='revoke'\n s.sendall(b'after')\n try:\n  s.recv(64)\n except TimeoutError: pass\n else: raise AssertionError('established flow not blocked')\n try:\n  socket.create_connection(('10.77.20.2',8443),timeout=2)\n except TimeoutError: pass\n else: raise AssertionError('new connection not blocked')"])
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        self.client = Some(Server(child));
        let client = &mut self.client.as_mut().expect("owned client").0;
        let output = client.stdout.as_mut().expect("piped stdout");
        use std::os::fd::AsRawFd;
        let mut poll = libc::pollfd {
            fd: output.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&mut poll, 1, 5000) } <= 0 {
            return Err(io::Error::other("established probe not ready"));
        }
        use std::io::Read;
        let mut ready = [0; 6];
        output.read_exact(&mut ready)?;
        if &ready != b"ready\n" {
            return Err(io::Error::other("unexpected probe readiness"));
        }
        if !client_process_verified(client.id(), &uid, &gid)? {
            return Err(io::Error::other(
                "established client identity verification failed",
            ));
        }
        if !self.crash {
            println!("REA_ENROLLED_PACKET_UID_OK");
        }
        Ok(())
    }

    fn verify_block(&mut self) -> io::Result<()> {
        let Some(client) = self.client.as_mut() else {
            return Ok(());
        };
        client
            .0
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("missing probe stdin"))?
            .write_all(b"revoke\n")?;
        for _ in 0..80 {
            if let Some(status) = client.0.try_wait()? {
                if !status.success() {
                    return Err(io::Error::other("revocation packet probe failed"));
                }
                self.verified.set(true);
                println!("REA_ENROLLED_FLOWS_REVOKED");
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(io::Error::other("revocation probe timed out"))
    }
}

impl SessionDriver for CheckedSession {
    fn execute(&mut self, step: Step, rules: Option<&str>) -> io::Result<()> {
        let result = self.inner.execute(step, rules);
        let result = match step {
            Step::LaunchUnprivileged if result.is_ok() => self.start_packets(),
            Step::BlockTraffic => {
                let checked = result.and_then(|()| self.verify_block());
                self.client = None;
                self.server = None;
                checked
            }
            _ => result,
        };
        if let Err(error) = &result {
            eprintln!("fixture step {step:?}: {error}");
        }
        result
    }

    fn disconnect(&mut self) -> io::Result<()> {
        self.inner.disconnect()
    }

    fn stop(&mut self) -> io::Result<()> {
        self.client = None;
        self.server = None;
        self.inner.stop()
    }
}

fn main() -> io::Result<()> {
    if std::env::consts::ARCH != "aarch64"
        || unsafe { libc::geteuid() } != 0
        || !fs::read_to_string("/etc/os-release")?
            .lines()
            .any(|s| s == "ID=rea-mobile")
        || !fs::read_to_string("/proc/cmdline")?
            .split_whitespace()
            .any(|s| s == "rea.network-fixture=1")
    {
        return Err(io::Error::other("disposable guest required"));
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (admin, daemon, crash) = match args.as_slice() {
        [admin, daemon] => (admin, daemon, false),
        [admin, daemon, mode] if mode == "--crash-fixture" => (admin, daemon, true),
        _ => return Err(io::Error::other("invalid fixture arguments")),
    };
    let admin = admin.parse().map_err(io::Error::other)?;
    let daemon = daemon.parse().map_err(io::Error::other)?;
    let base = Path::new("/etc/rea-core");
    let _fixture = lock(Path::new("/run/rea-network-fixture.lock"))?;
    let _enrollment = lock(&base.join("enrollment.lock"))?;
    let apps = Enrollments::load(&base.join("apps"), admin, daemon)?;
    let app = apps
        .named("netreader")
        .ok_or_else(|| io::Error::other("missing reader"))?;
    let other = apps
        .named("netother")
        .ok_or_else(|| io::Error::other("missing other"))?;
    let registry = NetworkRegistry::load(&base.join("network-grants"))?;
    let grant = registry
        .authorization(&apps, &app.id, Some(app.uid))
        .ok_or_else(|| io::Error::other("missing valid reader grant"))?;
    if registry
        .authorization(&apps, &app.id, Some(other.uid))
        .is_some()
        || registry
            .authorization(&apps, &other.id, Some(other.uid))
            .is_some()
    {
        return Err(io::Error::other("unexpected other grant"));
    }
    let verified = std::rc::Rc::new(std::cell::Cell::new(false));
    let driver = CheckedSession {
        inner: FixtureSession::new(grant.clone())?,
        reader: app.uid,
        other: other.uid,
        server: None,
        client: None,
        verified: verified.clone(),
        crash,
    };
    let backend = RegistryBackend::new(driver, base.to_owned(), app, admin, daemon)?;
    let mut supervisor = Supervisor::new(backend, app, Some(app.uid), &grant)
        .ok_or_else(|| io::Error::other("supervisor rejected grant"))?;
    if supervisor.reconcile() != Outcome::Running {
        let _ = supervisor.revoke();
        return Err(io::Error::other("fixture session activation failed"));
    }
    if crash {
        // The same CheckedSession has established and echoed TCP data.
        // Publish readiness exclusively to the trusted guest parent.
        let ready = Path::new("/run/rea-network-owner/crash-ready");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(ready)?;
        writeln!(file, "{}", std::process::id())?;
        file.sync_all()?;
        // Parent must forcibly terminate this actual supervisor.
        // Bounded fallback is a test failure, not successful recovery.
        thread::sleep(Duration::from_secs(20));
        let _ = supervisor.revoke();
        return Err(io::Error::other("crash injection did not arrive"));
    }
    println!("REA_ENROLLED_SESSION_RUNNING");
    // Simulate a committed administrative revoke while holding the same lock.
    // Never invoke a second locking process from this transaction.
    if let Err(error) = fs::remove_file(base.join("network-grants/netreader")) {
        let _ = supervisor.revoke();
        return Err(error);
    }
    if supervisor.reconcile() != Outcome::Closed {
        let _ = supervisor.recover_quarantine();
        return Err(io::Error::other("revoked session not closed"));
    }
    if !verified.get() {
        return Err(io::Error::other("firewall boundary was not verified"));
    }
    println!("REA_ENROLLED_SESSION_REVOKED");
    if NetworkRegistry::reload_authorization(base, &app.id, Some(app.uid), admin, daemon).is_ok() {
        return Err(io::Error::other("revoked grant still authorizes"));
    }
    println!("REA_ENROLLED_SESSION_FIXTURE_OK");
    Ok(())
}
