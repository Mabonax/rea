#!/usr/bin/env python3
"""Disposable Linux credential probe; no REA service or registry changes."""
import json
import os
import socket
import struct
import subprocess
import tempfile

CREDS = struct.Struct('3i')


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def main():
    check(os.geteuid() == 0, 'requires root to launch disposable distinct-UID children')
    results = []
    child_code = '''import socket, sys
s = socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET)
s.settimeout(2)
s.connect(sys.argv[1])
s.send(b"credential-probe")
assert s.recv(32) == b"ok"
s.close()
'''
    with tempfile.TemporaryDirectory(prefix='rea-uid-probe-') as directory:
        os.chmod(directory, 0o711)
        path = directory + '/probe.sock'
        with socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET) as listener:
            listener.settimeout(3)
            listener.setsockopt(socket.SOL_SOCKET, socket.SO_PASSCRED, 1)
            listener.bind(path)
            os.chmod(path, 0o666)
            listener.listen(2)
            for uid in (65534, 1):
                child = subprocess.Popen(['setpriv', f'--reuid={uid}', f'--regid={uid}', '--clear-groups', '--no-new-privs', '--', '/usr/bin/python3', '-c', child_code, path])
                try:
                    connection, _ = listener.accept()
                    with connection:
                        connection.settimeout(2)
                        peer = CREDS.unpack(connection.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, CREDS.size))
                        data, ancillary, flags, _ = connection.recvmsg(512, socket.CMSG_SPACE(CREDS.size))
                        messages = [CREDS.unpack(payload) for level, kind, payload in ancillary if level == socket.SOL_SOCKET and kind == socket.SCM_CREDENTIALS]
                        check(not flags & (socket.MSG_TRUNC | socket.MSG_CTRUNC), 'truncated message')
                        check(data == b'credential-probe' and messages == [peer], 'connection/message mismatch')
                        check(peer == (child.pid, uid, uid), 'unexpected kernel identity')
                        connection.send(b'ok')
                    check(child.wait(timeout=3) == 0, 'child failed')
                    results.append({'uid': uid, 'gid': uid, 'connection_and_message_match': True})
                finally:
                    if child.poll() is None:
                        child.kill()
                        child.wait()
    check(results[0]['uid'] != results[1]['uid'], 'identities not distinct')
    print(json.dumps({'kernel': os.uname().release, 'scope': 'kernel credentials only', 'checks': results}, indent=2))


if __name__ == '__main__':
    main()
