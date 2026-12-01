//! One bounded exchange on a directly accepted Linux sequenced-packet socket.
use crate::{
    TrustedCaller,
    broker::{AuthorizationBroker, Decision},
    broker_credentials::{self, Peer},
    broker_protocol,
};
use std::{io, mem, os::fd::{AsRawFd, OwnedFd}};

fn denied() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "invalid broker connection")
}

fn connection_peer(socket: &OwnedFd) -> io::Result<Peer> {
    let fd = socket.as_raw_fd();
    let mut domain: libc::c_int = 0;
    let mut domain_len = mem::size_of_val(&domain) as libc::socklen_t;
    // SAFETY: both outputs are live and correctly sized.
    if unsafe {
        libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_DOMAIN,
            (&mut domain as *mut libc::c_int).cast(), &mut domain_len)
    } != 0 || domain_len as usize != mem::size_of_val(&domain) || domain != libc::AF_UNIX {
        return Err(denied());
    }
    let mut kind: libc::c_int = 0;
    let mut len = mem::size_of_val(&kind) as libc::socklen_t;
    // SAFETY: both output pointers refer to live writable storage.
    if unsafe {
        libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_TYPE,
            (&mut kind as *mut libc::c_int).cast(), &mut len)
    } != 0 || len as usize != mem::size_of_val(&kind) || kind != libc::SOCK_SEQPACKET {
        return Err(denied());
    }
    let mut credentials = mem::MaybeUninit::<libc::ucred>::uninit();
    let mut len = mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: the kernel writes at most the specified credential buffer.
    if unsafe {
        libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_PEERCRED,
            credentials.as_mut_ptr().cast(), &mut len)
    } != 0 || len as usize != mem::size_of::<libc::ucred>() {
        return Err(denied());
    }
    // SAFETY: the successful call initialized the complete structure.
    let c = unsafe { credentials.assume_init() };
    if c.pid <= 0 || c.uid == u32::MAX || c.gid == u32::MAX {
        return Err(denied());
    }
    Ok(Peer { pid: c.pid, uid: c.uid, gid: c.gid })
}

fn configure_deadlines(socket: &OwnedFd) -> io::Result<()> {
    let timeout = libc::timeval { tv_sec: 1, tv_usec: 0 };
    for option in [libc::SO_RCVTIMEO, libc::SO_SNDTIMEO] {
        // SAFETY: timeout is live and correctly sized.
        if unsafe {
            libc::setsockopt(socket.as_raw_fd(), libc::SOL_SOCKET, option,
                (&timeout as *const libc::timeval).cast(),
                mem::size_of_val(&timeout) as libc::socklen_t)
        } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Consumes an accepted socket, so this exchange cannot reuse the connection.
/// The listener MUST enable SO_PASSCRED before accepting connections.
/// This function neither creates a listener nor executes network operations.
pub fn serve_once(socket: OwnedFd, broker: &AuthorizationBroker) -> io::Result<Decision> {
    let peer = connection_peer(&socket)?;
    configure_deadlines(&socket)?;
    let record = broker_credentials::receive(&socket)?;
    let decision = if record.peer != peer {
        Decision::Denied
    } else {
        match broker_protocol::parse(&record.bytes) {
            Ok(request) => broker.inspect(
                &request, TrustedCaller::from_verified_record(peer.uid),
            ),
            Err(_) => Decision::Denied,
        }
    };
    let response = broker_protocol::response(decision);
    // SAFETY: response is immutable and live; MSG_NOSIGNAL avoids SIGPIPE.
    let written = unsafe {
        libc::send(socket.as_raw_fd(), response.as_ptr().cast(), response.len(),
            libc::MSG_NOSIGNAL)
    };
    if written < 0 {
        return Err(io::Error::last_os_error());
    }
    if written as usize != response.len() {
        return Err(io::Error::new(io::ErrorKind::WriteZero, "short broker reply"));
    }
    Ok(decision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, os::fd::FromRawFd, rc::Rc};
    use crate::{Error, authorization::Registry};
    use rea_policy::{enrollment::App, network::NetworkGrant};

    struct CountingRegistry(Rc<Cell<usize>>, Option<NetworkGrant>);

    impl Registry for CountingRegistry {
        fn reload(&self, _app: &str, _uid: u32) -> Result<(App, NetworkGrant), Error> {
            self.0.set(self.0.get() + 1);
            self.1.clone().map(|grant| (grant.enrollment.clone(), grant)).ok_or(Error::Registry)
        }
    }

    fn pair() -> (OwnedFd, OwnedFd) {
        let mut fds = [-1; 2];
        // SAFETY: fds is writable for exactly two descriptors.
        assert_eq!(unsafe {
            libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC,
                0, fds.as_mut_ptr())
        }, 0);
        // SAFETY: socketpair succeeded and each descriptor is owned once.
        unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) }
    }

    const VALID: &str = r#"{"version":1,"operation":"inspect_tcp","application":"reader","generation":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","destination":"10.77.20.2","port":8443}"#;

    fn send_record(client: &OwnedFd, bytes: &[u8]) {
        // SAFETY: the borrowed buffer is valid for the duration of send.
        assert_eq!(unsafe {
            libc::send(client.as_raw_fd(), bytes.as_ptr().cast(), bytes.len(), libc::MSG_NOSIGNAL)
        }, bytes.len() as isize);
    }

    #[test]
    fn exact_grant_over_socket_and_one_lookup_per_connection() {
        let (server, client) = pair();
        broker_credentials::enable_credentials(&server).unwrap();
        let peer = connection_peer(&server).unwrap();
        let request = broker_protocol::parse(VALID.as_bytes()).unwrap();
        // Select fixture-only reserved UIDs distinct from the actual caller.
        let reserved: Vec<u32> = (1..=3).filter(|uid| *uid != peer.uid).take(2).collect();
        let grant = NetworkGrant {
            enrollment: App {
                id: request.application,
                uid: peer.uid,
                generation: request.generation,
            },
            destination: request.destination,
            port: request.port,
            action: request.action,
        };
        let calls = Rc::new(Cell::new(0));
        let broker = AuthorizationBroker::test_registry(
            Box::new(CountingRegistry(calls.clone(), Some(grant))),
            reserved[0], reserved[1],
        );
        send_record(&client, VALID.as_bytes());
        send_record(&client, VALID.as_bytes());
        // Root must remain denied even if the fixture claims an exact grant.
        let expected = if peer.uid == 0 { Decision::Denied } else { Decision::GrantMatches };
        assert_eq!(serve_once(server, &broker).unwrap(), expected);
        assert_eq!(calls.get(), if peer.uid == 0 { 0 } else { 1 });
        let mut reply = [0u8; 128];
        // SAFETY: reply is writable and recv is nonblocking.
        let size = unsafe {
            libc::recv(client.as_raw_fd(), reply.as_mut_ptr().cast(), reply.len(), libc::MSG_DONTWAIT)
        };
        assert!(size > 0);
        assert_eq!(&reply[..size as usize], broker_protocol::response(expected));
        // The second queued request must not receive another response.
        // Closing a socket with unread input may yield ECONNRESET or EOF.
        let second = unsafe {
            libc::recv(client.as_raw_fd(), reply.as_mut_ptr().cast(), reply.len(), libc::MSG_DONTWAIT)
        };
        assert!(second == 0 || (second < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ECONNRESET)));
    }

    #[test]
    fn disconnected_client_fails_closed_without_registry_access() {
        let (server, client) = pair();
        broker_credentials::enable_credentials(&server).unwrap();
        drop(client);
        let calls = Rc::new(Cell::new(0));
        let broker = AuthorizationBroker::test_registry(
            Box::new(CountingRegistry(calls.clone(), None)), 1000, 999,
        );
        assert!(serve_once(server, &broker).is_err());
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn malformed_record_is_denied_over_real_socket() {
        let (server, client) = pair();
        broker_credentials::enable_credentials(&server).unwrap();
        let request = b"not json";
        // SAFETY: request buffer is live for this send.
        assert_eq!(unsafe {
            libc::send(client.as_raw_fd(), request.as_ptr().cast(), request.len(),
                libc::MSG_NOSIGNAL)
        }, request.len() as isize);
        let broker = AuthorizationBroker::host(1000, 999).unwrap();
        assert_eq!(serve_once(server, &broker).unwrap(), Decision::Denied);
        let mut reply = [0u8; 128];
        // SAFETY: reply is writable; nonblocking ensures the test cannot hang.
        let size = unsafe {
            libc::recv(client.as_raw_fd(), reply.as_mut_ptr().cast(), reply.len(),
                libc::MSG_DONTWAIT)
        };
        assert!(size > 0);
        assert_eq!(&reply[..size as usize], broker_protocol::response(Decision::Denied));
    }

    #[test]
    fn stalled_client_is_bounded() {
        let (server, _client) = pair();
        broker_credentials::enable_credentials(&server).unwrap();
        let broker = AuthorizationBroker::host(1000, 999).unwrap();
        let start = std::time::Instant::now();
        let error = serve_once(server, &broker).unwrap_err();
        assert!(matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut));
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn different_process_on_inherited_connection_is_denied() {
        use std::os::unix::process::CommandExt;
        let (server, client) = pair();
        broker_credentials::enable_credentials(&server).unwrap();
        let parent = connection_peer(&server).unwrap();
        // Use a child shell to write one valid record on an inherited
        // descriptor. This is an actual different PID, even at the same UID.
        let mut command = std::process::Command::new("/bin/sh");
        command.args(["-c", r#"printf '%s' '{"version":1,"operation":"inspect_tcp","application":"reader","generation":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","destination":"10.77.20.2","port":8443}'"#]);
        let fd = client.as_raw_fd();
        // SAFETY: pre_exec performs only an async-signal-safe dup2.
        unsafe {
            command.pre_exec(move || {
                if libc::dup2(fd, libc::STDOUT_FILENO) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn().unwrap();
        assert_ne!(child.id(), parent.pid as u32);
        assert!(child.wait().unwrap().success());
        let calls = Rc::new(Cell::new(0));
        let broker = AuthorizationBroker::test_registry(
            Box::new(CountingRegistry(calls.clone(), None)), 1000, 999,
        );
        assert_eq!(serve_once(server, &broker).unwrap(), Decision::Denied);
        assert_eq!(calls.get(), 0, "mismatched peer must not reach registry");
    }

    #[test]
    fn absent_message_credentials_fail_closed() {
        let (server, client) = pair();
        let request = b"request";
        // SAFETY: request buffer is live for this send.
        assert_eq!(unsafe {
            libc::send(client.as_raw_fd(), request.as_ptr().cast(), request.len(),
                libc::MSG_NOSIGNAL)
        }, request.len() as isize);
        let broker = AuthorizationBroker::host(1000, 999).unwrap();
        assert!(serve_once(server, &broker).is_err());
    }
}
