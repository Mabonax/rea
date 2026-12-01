//! Linux credential-bearing record receiver. No listener or privileged operations.
use crate::broker_protocol::MAX_REQUEST_BYTES;
use std::{io, mem, os::fd::AsRawFd};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Peer {
    pub pid: libc::pid_t,
    pub uid: libc::uid_t,
    pub gid: libc::gid_t,
}

// Linux UAPI SCM_PIDFD (since Linux 6.5). Kept local for libc portability.
const SCM_PIDFD_LINUX: libc::c_int = 0x04;

pub struct Record {
    pub peer: Peer,
    pub bytes: Vec<u8>,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "invalid broker credentials or record")
}

/// Must be enabled on the receiving socket before any sender can queue data.
pub fn enable_credentials(socket: &impl AsRawFd) -> io::Result<()> {
    let enabled: libc::c_int = 1;
    // SAFETY: the value and length describe a live integer.
    let result = unsafe {
        libc::setsockopt(
            socket.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PASSCRED,
            (&enabled as *const libc::c_int).cast(),
            mem::size_of_val(&enabled) as libc::socklen_t,
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Receive exactly one record from a datagram or sequenced-packet socket.
/// Never call on a stream: partial reads do not delimit authenticated messages.
/// The caller supplies a socket with a bounded read deadline.
pub fn receive(socket: &impl AsRawFd) -> io::Result<Record> {
    let fd = socket.as_raw_fd();
    let mut domain: libc::c_int = 0;
    let mut domain_len = mem::size_of_val(&domain) as libc::socklen_t;
    // SAFETY: getsockopt writes only to the live integer and length.
    if unsafe {
        libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_DOMAIN,
            (&mut domain as *mut libc::c_int).cast(), &mut domain_len)
    } != 0 || domain_len as usize != mem::size_of_val(&domain) || domain != libc::AF_UNIX {
        return Err(invalid());
    }
    let mut kind: libc::c_int = 0;
    let mut len = mem::size_of_val(&kind) as libc::socklen_t;
    // SAFETY: getsockopt writes into the live integer and length.
    if unsafe {
        libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_TYPE,
            (&mut kind as *mut libc::c_int).cast(), &mut len)
    } != 0 || len as usize != mem::size_of_val(&kind)
        || !matches!(kind, libc::SOCK_DGRAM | libc::SOCK_SEQPACKET)
    {
        return Err(invalid());
    }
    let mut bytes = [0u8; MAX_REQUEST_BYTES];
    // Aligned storage for ancillary headers and received credentials/rights.
    // Excess rights are closed by Linux when the control buffer is truncated.
    let mut control = [0usize; 256];
    let mut iov = libc::iovec {
        iov_base: bytes.as_mut_ptr().cast(),
        iov_len: bytes.len(),
    };
    // SAFETY: zero is a valid initial representation of msghdr; all used
    // pointers below refer to live buffers for the duration of recvmsg.
    let mut msg: libc::msghdr = unsafe { mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen = mem::size_of_val(&control);
    // SAFETY: buffers are writable and live; CLOEXEC is atomic for rights.
    let count = unsafe { libc::recvmsg(fd, &mut msg, libc::MSG_CMSG_CLOEXEC) };
    if count < 0 {
        return Err(io::Error::last_os_error());
    }
    if msg.msg_controllen > mem::size_of_val(&control) {
        return Err(invalid());
    }
    let mut rejected = count == 0 || count as usize > bytes.len()
        || msg.msg_flags & (libc::MSG_TRUNC | libc::MSG_CTRUNC) != 0;
    let mut peer = None;
    // SAFETY: headers are constructed by the kernel within the supplied
    // aligned buffer. Validate lengths before reading each payload.
    unsafe {
        let mut header = libc::CMSG_FIRSTHDR(&msg);
        let start = msg.msg_control as usize;
        let end = start + msg.msg_controllen;
        let prefix = libc::CMSG_LEN(0) as usize;
        while !header.is_null() {
            let offset = header as usize;
            if offset < start || offset > end || end - offset < mem::size_of::<libc::cmsghdr>() {
                rejected = true;
                break;
            }
            let h = &*header;
            if h.cmsg_len < prefix || h.cmsg_len > end - offset
            {
                rejected = true;
                break;
            }
            let payload = h.cmsg_len - prefix;
            let data = libc::CMSG_DATA(header);
            match (h.cmsg_level, h.cmsg_type) {
                (libc::SOL_SOCKET, libc::SCM_CREDENTIALS)
                    if payload == mem::size_of::<libc::ucred>() =>
                {
                    let c = data.cast::<libc::ucred>().read_unaligned();
                    if peer.is_some() || c.pid <= 0 || c.uid == u32::MAX || c.gid == u32::MAX {
                        rejected = true;
                    }
                    peer = Some(Peer { pid: c.pid, uid: c.uid, gid: c.gid });
                }
                (libc::SOL_SOCKET, libc::SCM_RIGHTS | SCM_PIDFD_LINUX) => {
                    // Reject all transfers, but close every descriptor already
                    // installed by the kernel, even on a truncated message.
                    rejected = true;
                    for i in 0..payload / mem::size_of::<libc::c_int>() {
                        let received = data.cast::<libc::c_int>().add(i).read_unaligned();
                        if received >= 0 {
                            libc::close(received);
                        }
                    }
                }
                _ => rejected = true,
            }
            header = libc::CMSG_NXTHDR(&msg, header);
        }
    }
    if rejected {
        return Err(invalid());
    }
    Ok(Record {
        peer: peer.ok_or_else(invalid)?,
        bytes: bytes[..count as usize].to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::unix::net::{UnixDatagram, UnixStream}, time::Duration};

    #[test]
    fn kernel_credentials_accompany_record() {
        let (server, client) = UnixDatagram::pair().unwrap();
        server.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        enable_credentials(&server).unwrap();
        client.send(b"request").unwrap();
        let record = receive(&server).unwrap();
        assert_eq!(record.bytes, b"request");
        // SAFETY: these process credential functions take no pointers.
        assert_eq!(record.peer.uid, unsafe { libc::getuid() });
        assert_eq!(record.peer.gid, unsafe { libc::getgid() });
        assert_eq!(record.peer.pid, unsafe { libc::getpid() });
    }

    #[test]
    fn missing_credentials_and_truncated_records_are_rejected() {
        let (server, client) = UnixDatagram::pair().unwrap();
        server.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        client.send(b"no credentials").unwrap();
        assert!(receive(&server).is_err());
        enable_credentials(&server).unwrap();
        client.send(&[b'x'; MAX_REQUEST_BYTES + 1]).unwrap();
        assert!(receive(&server).is_err());
    }

    #[test]
    fn transferred_descriptors_are_rejected_and_closed() {
        check_rights_cleanup(false);
        check_rights_cleanup(true);
    }

    fn check_rights_cleanup(oversized: bool) {
        use std::io::Read;
        let (server, client) = UnixDatagram::pair().unwrap();
        server.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        enable_credentials(&server).unwrap();
        // A separate stream pair gives a lifetime-based leak check without
        // relying on global descriptor counts in parallel tests.
        let (mut observer, transferred) = UnixStream::pair().unwrap();
        let (mut observer_two, transferred_two) = UnixStream::pair().unwrap();
        observer_two.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        observer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        let mut bytes = vec![b'x'; if oversized { MAX_REQUEST_BYTES + 1 } else { 1 }];
        let mut iov = libc::iovec { iov_base: bytes.as_mut_ptr().cast(), iov_len: bytes.len() };
        let mut control = [0usize; 8];
        // SAFETY: zeroed msghdr is initialized below with live aligned buffers.
        let mut msg: libc::msghdr = unsafe { mem::zeroed() };
        msg.msg_iov = &mut iov;
        msg.msg_iovlen = 1;
        msg.msg_control = control.as_mut_ptr().cast();
        // SAFETY: control storage is aligned and large enough for one descriptor.
        unsafe {
            msg.msg_controllen = libc::CMSG_SPACE((2 * mem::size_of::<libc::c_int>()) as u32) as usize;
            let header = libc::CMSG_FIRSTHDR(&msg);
            assert!(!header.is_null());
            (*header).cmsg_level = libc::SOL_SOCKET;
            (*header).cmsg_type = libc::SCM_RIGHTS;
            (*header).cmsg_len = libc::CMSG_LEN(mem::size_of::<libc::c_int>() as u32) as usize;
            let data = libc::CMSG_DATA(header).cast::<libc::c_int>();
            data.write_unaligned(transferred.as_raw_fd());
            data.add(1).write_unaligned(transferred_two.as_raw_fd());
            assert_eq!(libc::sendmsg(client.as_raw_fd(), &msg, libc::MSG_NOSIGNAL), bytes.len() as isize);
        }
        drop(transferred);
        drop(transferred_two);
        assert!(receive(&server).is_err());
        // EOF proves no received copy of the transferred endpoint remains.
        let mut byte = [0];
        assert_eq!(observer.read(&mut byte).unwrap(), 0);
        assert_eq!(observer_two.read(&mut byte).unwrap(), 0);
    }

    #[test]
    fn stream_sockets_are_not_record_transports() {
        let (server, _client) = UnixStream::pair().unwrap();
        assert!(receive(&server).is_err());
    }
}
