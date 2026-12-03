#!/usr/bin/env python3
"""Test staged bus policy with a disposable mock service; never touch system bus."""
import ctypes as c
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

NAME = "org.realinux.Mobile1.Network"
PATH = "/org/realinux/Mobile1/Network"


def owner(address):
    lib = c.CDLL("libdbus-1.so.3")
    P, S, I = c.c_void_p, c.c_char_p, c.c_int
    for name, rest, args in [
        ("dbus_connection_open_private", P, [S, P]),
        ("dbus_bus_register", I, [P, P]),
        ("dbus_bus_get_unique_name", S, [P]),
        ("dbus_bus_request_name", I, [P, S, c.c_uint, P]),
        ("dbus_connection_read_write", I, [P, I]),
        ("dbus_connection_pop_message", P, [P]),
        ("dbus_message_get_type", I, [P]),
        ("dbus_message_new_method_return", P, [P]),
        ("dbus_connection_send", I, [P, P, P]),
        ("dbus_connection_flush", None, [P]),
        ("dbus_message_unref", None, [P]),
    ]:
        f = getattr(lib, name)
        f.restype, f.argtypes = rest, args
    conn = lib.dbus_connection_open_private(address.encode(), None)
    if not conn or not lib.dbus_bus_register(conn, None):
        raise RuntimeError("mock connection failed")
    result = lib.dbus_bus_request_name(conn, NAME.encode(), 4, None)
    if result != 1:
        raise RuntimeError("mock ownership failed")
    print(lib.dbus_bus_get_unique_name(conn).decode(), flush=True)
    while lib.dbus_connection_read_write(conn, 100):
        message = lib.dbus_connection_pop_message(conn)
        if message:
            if lib.dbus_message_get_type(message) == 1:
                reply = lib.dbus_message_new_method_return(message)
                if not reply or not lib.dbus_connection_send(conn, reply, None):
                    raise RuntimeError("mock reply failed")
                lib.dbus_connection_flush(conn)
                lib.dbus_message_unref(reply)
            lib.dbus_message_unref(message)


def identity(uid):
    return ["setpriv", f"--reuid={uid}", f"--regid={uid}", "--clear-groups", "--no-new-privs"]


def main():
    if os.geteuid() != 0:
        raise RuntimeError("run only in a disposable root Linux container or guest")
    import pwd
    for name, uid in [("daemon", 1), ("bin", 2), ("nobody", 65534)]:
        if pwd.getpwnam(name).pw_uid != uid:
            raise RuntimeError("diagnostic account mapping differs")
    policy = (Path(__file__).resolve().parent.parent / "guest" / "org.realinux.Mobile1.Network.conf").read_text()
    policy = policy[policy.index("<busconfig>") + len("<busconfig>"):policy.index("</busconfig>")]
    policy = policy.replace('user="rea-networkd"', 'user="daemon"').replace('user="rea-admin"', 'user="bin"')
    results = []
    with tempfile.TemporaryDirectory(prefix="rea-dbus-policy-") as directory:
        root = Path(directory)
        root.chmod(0o755)
        mock = root / "probe.py"
        mock.write_text(Path(__file__).read_text())
        mock.chmod(0o644)
        config = root / "bus.conf"
        config.write_text(f"""<busconfig><type>system</type><listen>unix:path={root}/bus</listen><auth>EXTERNAL</auth>
<policy context="default"><allow user="*"/><allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/></policy>
{policy}</busconfig>""")
        bus = subprocess.Popen(["dbus-daemon", "--nofork", f"--config-file={config}", "--print-address=1"], stdout=subprocess.PIPE, text=True)
        service = None
        try:
            import select
            if not select.select([bus.stdout], [], [], 5)[0]:
                raise RuntimeError("bus startup timed out")
            address = bus.stdout.readline().strip()
            if not address.startswith("unix:"):
                raise RuntimeError("unexpected bus address")
            def call(uid, destination, path, method, *args):
                return subprocess.run(
                    identity(uid) + ["dbus-send", f"--bus={address}", "--print-reply",
                    "--reply-timeout=1000", f"--dest={destination}", path, method, *args],
                    capture_output=True, text=True, timeout=3,
                )

            def verify(label, result, allowed):
                passed = result.returncode == 0 if allowed else (
                    result.returncode != 0 and
                    "org.freedesktop.DBus.Error.AccessDenied" in result.stderr
                )
                if not passed:
                    raise RuntimeError(f"unexpected decision {label}: {result.stderr}")
                results.append({"test": label, "allowed": allowed})

            # Test ownership before the legitimate owner starts, so failure
            # cannot be attributed to a name already being occupied.
            for uid in (2, 65534):
                verify(f"unauthorized ownership {uid}", call(
                    uid, "org.freedesktop.DBus", "/org/freedesktop/DBus",
                    "org.freedesktop.DBus.RequestName", f"string:{NAME}", "uint32:4",
                ), False)
            service = subprocess.Popen(identity(1) + ["/usr/bin/python3", str(mock), "--owner", address], stdout=subprocess.PIPE, text=True)
            if not select.select([service.stdout], [], [], 5)[0]:
                raise RuntimeError("mock service not ready")
            unique = service.stdout.readline().strip()
            if not unique.startswith(":"):
                raise RuntimeError("mock service ownership failed")
            for destination in (NAME, unique):
                for uid in (2, 65534):
                    for method in ("GetStatus", "GetCapabilities", "GetTelemetry", "GetMyNetworkStatus"):
                        allowed = uid == 2 or method == "GetMyNetworkStatus"
                        verify(f"{destination} {uid} {method}", call(
                            uid, destination, PATH, f"{NAME}.{method}",
                        ), allowed)
                    verify(f"{destination} {uid} wrong path", call(
                        uid, destination, PATH + "/Wrong", f"{NAME}.GetMyNetworkStatus",
                    ), False)
                    verify(f"{destination} {uid} wrong interface", call(
                        uid, destination, PATH, "org.example.Wrong.GetMyNetworkStatus",
                    ), False)
        finally:
            for process in (service, bus):
                if process is not None:
                    process.terminate()
                    try:
                        process.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()
    print(json.dumps({"scope": "mock D-Bus policy only", "checks": results}, indent=2))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--owner":
        owner(sys.argv[2])
    else:
        main()
