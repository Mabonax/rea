#!/usr/bin/env python3
"""Unprivileged Linux socket semantics probe; not a Rust broker test."""
import array
import json
import os
import socket
import struct

CREDS = struct.Struct('3i')
INT_SIZE = array.array('i').itemsize
SCM_PIDFD = 4
SO_PASSPIDFD = 76


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def credentials(ancillary):
    matches = [CREDS.unpack(data) for level, kind, data in ancillary
               if level == socket.SOL_SOCKET and kind == socket.SCM_CREDENTIALS]
    require(len(matches) == 1, 'expected one credential record')
    return matches[0]


def probe():
    require(os.getuid() != 0, 'run as nonroot')
    results = {}
    server, client = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    with server, client:
        server.settimeout(2)
        server.setsockopt(socket.SOL_SOCKET, socket.SO_PASSCRED, 1)
        peer = CREDS.unpack(server.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, CREDS.size))
        client.send(b'original')
        data, anc, flags, _ = server.recvmsg(512, 256)
        require(data == b'original' and not flags & socket.MSG_CTRUNC, 'original record invalid')
        require(credentials(anc) == peer, 'original credentials mismatch')
        results['original_credentials_match'] = True
        pid = os.fork()
        if pid == 0:
            try:
                server.close()
                client.send(b'inherited')
                os._exit(0)
            except BaseException:
                os._exit(1)
        try:
            data, anc, flags, _ = server.recvmsg(512, 256)
            actual = credentials(anc)
            require(data == b'inherited' and actual[0] == pid and actual != peer, 'inherited credentials not distinct')
        finally:
            _, status = os.waitpid(pid, 0)
        require(status == 0, 'child failed')
        results['inherited_descriptor_pid_differs'] = True
        client.send(b'x' * 513)
        data, anc, flags, _ = server.recvmsg(512, 256)
        require(len(data) == 512 and flags & socket.MSG_TRUNC, 'oversize not signalled')
        results['oversize_flag'] = True
    server, client = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    with server, client:
        server.settimeout(2)
        server.setsockopt(socket.SOL_SOCKET, socket.SO_PASSCRED, 1)
        observer, transferred = socket.socketpair()
        with observer, transferred:
            observer.settimeout(2)
            rights = array.array('i', [transferred.fileno()] * 8)
            client.sendmsg([b'x'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, rights)])
            transferred.close()
            data, anc, flags, _ = server.recvmsg(512, socket.CMSG_SPACE(CREDS.size) + socket.CMSG_SPACE(INT_SIZE), socket.MSG_CMSG_CLOEXEC)
            received = []
            try:
                for level, kind, payload in anc:
                    if level == socket.SOL_SOCKET and kind == socket.SCM_RIGHTS:
                        fds = array.array('i')
                        fds.frombytes(payload[:len(payload) - len(payload) % INT_SIZE])
                        received.extend(fds)
                require(flags & socket.MSG_CTRUNC, 'control truncation not signalled')
                require(received, 'no delivered descriptor to test')
                require(all(not os.get_inheritable(fd) for fd in received), 'CLOEXEC missing')
            finally:
                for fd in received:
                    os.close(fd)
            require(observer.recv(1) == b'', 'descriptor lifetime leak')
            results['truncated_rights_cloexec_and_eof'] = True
    server, client = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    with server, client:
        server.settimeout(2)
        server.setsockopt(socket.SOL_SOCKET, SO_PASSPIDFD, 1)
        client.send(b'pidfd')
        _, anc, flags, _ = server.recvmsg(512, 256, socket.MSG_CMSG_CLOEXEC)
        fds = [struct.unpack('i', data)[0] for level, kind, data in anc
               if level == socket.SOL_SOCKET and kind == SCM_PIDFD]
        try:
            require(len(fds) == 1 and not flags & socket.MSG_CTRUNC, 'expected one pidfd')
            require(not os.get_inheritable(fds[0]), 'pidfd CLOEXEC missing')
            require('Pid:' in open(f'/proc/self/fdinfo/{fds[0]}', encoding='utf-8').read(), 'not a pidfd')
        finally:
            for fd in fds:
                os.close(fd)
        results['pidfd_delivery_and_close'] = True
    return results


if __name__ == '__main__':
    print(json.dumps({'kernel': os.uname().release, 'uid': os.getuid(), 'scope': 'kernel semantics only', 'checks': probe()}, indent=2))
