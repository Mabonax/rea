#!/bin/sh
# Disposable REA guest only. No host links, forwarding or default routes.
set -eu
export PATH=/usr/sbin:/usr/bin:/sbin:/bin LC_ALL=C
[ "$(id -u)" -eq 0 ]
grep -Fxq 'ID=rea-mobile' /etc/os-release
grep -qw 'rea.network-fixture=1' /proc/cmdline
[ "$(uname -m)" = aarch64 ]
[ "$#" -eq 0 ]
for tool in ip nft flock timeout python3; do command -v "$tool" >/dev/null; done
umask 077
exec 9>/run/rea-network-fixture.lock
flock -n 9
rm -f /run/rea-network-probe-ready /run/rea-network-probe-revoked
# Require the offline QEMU profile and no pre-existing named resources.
[ "$(ip -o link show | wc -l)" -eq 1 ]
[ -z "$(ip netns list)" ]
[ -z "$(ip -4 route show table main)" ]
[ -z "$(ip -6 route show default)" ]
client=rea-fixture-client
server=rea-fixture-server
created_client=0
created_server=0
server_pid=
probe_pid=
cleanup() {
    if [ -n "$probe_pid" ]; then kill "$probe_pid" 2>/dev/null || :; wait "$probe_pid" 2>/dev/null || :; fi
    if [ -n "$server_pid" ]; then kill "$server_pid" 2>/dev/null || :; wait "$server_pid" 2>/dev/null || :; fi
    if [ "$created_client" -eq 1 ]; then ip netns del "$client" || :; fi
    if [ "$created_server" -eq 1 ]; then ip netns del "$server" || :; fi
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
ip netns add "$client"
created_client=1
ip netns add "$server"
created_server=1
# Create the pair directly inside the new namespaces, not the guest root namespace.
ip -n "$client" link add rea-client type veth peer name rea-server netns "$server"
# Install default-drop IPv4 and IPv6 rules before bringing interfaces up.
ip netns exec "$client" nft -f - <<'NFT'
table inet rea_fixture {
    chain input {
        type filter hook input priority 0; policy drop;
        ip saddr 10.77.20.2 tcp sport 8443 ct state established accept
    }
    chain output {
        type filter hook output priority 0; policy drop;
        ip daddr 10.77.20.2 tcp dport 8443 ct state { new, established } accept
    }
    chain forward {
        type filter hook forward priority 0; policy drop;
    }
}
NFT
ip netns exec "$server" nft -f - <<'NFT'
table inet rea_fixture {
    chain input {
        type filter hook input priority 0; policy drop;
        ip saddr 10.77.20.1 tcp dport { 8443, 8444 } ct state { new, established } accept
    }
    chain output {
        type filter hook output priority 0; policy drop;
        ip daddr 10.77.20.1 tcp sport { 8443, 8444 } ct state established accept
    }
    chain forward {
        type filter hook forward priority 0; policy drop;
    }
}
NFT
ip -n "$client" address add 10.77.20.1/24 dev rea-client
ip -n "$server" address add 10.77.20.2/24 dev rea-server
ip -n "$client" link set rea-client up
ip -n "$server" link set rea-server up
[ -z "$(ip -n "$client" route show default)" ]
[ -z "$(ip -n "$server" route show default)" ]
# Both ports really listen, so denial cannot be mistaken for a missing server.
ip netns exec "$server" python3 -u -c '
import selectors, socket, threading
def serve(conn):
    with conn:
        conn.settimeout(15)
        try:
            conn.sendall(b"rea-fixture")
            while True:
                data=conn.recv(64)
                if not data: return
                conn.sendall(data)
        except (TimeoutError, ConnectionError):
            pass
sel=selectors.DefaultSelector()
for port in (8443,8444):
    s=socket.socket()
    s.bind(("10.77.20.2",port))
    s.listen(4)
    sel.register(s,selectors.EVENT_READ)
print("REA_FIXTURE_LISTENING",flush=True)
while True:
    for key,_ in sel.select():
        conn,_=key.fileobj.accept()
        threading.Thread(target=serve,args=(conn,),daemon=True).start()
' > /run/rea-network-fixture-server.log 2>&1 &
server_pid=$!
ready=0
for attempt in 1 2 3 4 5 6 7 8 9 10; do
    if grep -Fxq REA_FIXTURE_LISTENING /run/rea-network-fixture-server.log; then ready=1; break; fi
    kill -0 "$server_pid"
    sleep 1
done
[ "$ready" -eq 1 ]
ip netns exec "$client" timeout 10 python3 -c '
import socket
with socket.create_connection(("10.77.20.2",8443),timeout=3) as s:
    assert s.recv(64)==b"rea-fixture"
try:
    with socket.create_connection(("10.77.20.2",8444),timeout=2):
        raise AssertionError("unexpected access to denied port")
except TimeoutError:
    pass
'
echo REA_NETWORK_ENDPOINT_OK
# Keep a real established connection open across rule replacement.
ip netns exec "$client" timeout 25 python3 -c '
import socket, time
from pathlib import Path
with socket.create_connection(("10.77.20.2",8443),timeout=3) as s:
    assert s.recv(64)==b"rea-fixture"
    s.sendall(b"before")
    assert s.recv(64)==b"before"
    Path("/run/rea-network-probe-ready").touch()
    for _ in range(100):
        if Path("/run/rea-network-probe-revoked").exists(): break
        time.sleep(.1)
    else: raise AssertionError("revocation barrier missing")
    s.settimeout(3)
    s.sendall(b"after")
    try:
        data=s.recv(64)
        raise AssertionError("unexpected established-flow response: "+repr(data))
    except TimeoutError:
        pass
' &
probe_pid=$!
for attempt in 1 2 3 4 5 6 7 8 9 10; do
    [ ! -f /run/rea-network-probe-ready ] || break
    kill -0 "$probe_pid"
    sleep 1
done
[ -f /run/rea-network-probe-ready ]
# Replace both chains atomically; no established-flow exception survives.
ip netns exec "$client" nft -f - <<'NFT'
flush chain inet rea_fixture output
flush chain inet rea_fixture input
NFT
touch /run/rea-network-probe-revoked
wait "$probe_pid"
probe_pid=
echo REA_NETWORK_ESTABLISHED_REVOKED
ip netns exec "$client" timeout 6 python3 -c '
import socket
try:
    with socket.create_connection(("10.77.20.2",8443),timeout=2):
        raise AssertionError("revoked endpoint remains accessible")
except TimeoutError:
    pass
'
echo REA_NETWORK_NEW_CONNECTION_REVOKED
cleanup
created_client=0
created_server=0
server_pid=
[ -z "$(ip netns list)" ]
[ "$(ip -o link show | wc -l)" -eq 1 ]
echo REA_NETWORK_FIXTURE_OK
