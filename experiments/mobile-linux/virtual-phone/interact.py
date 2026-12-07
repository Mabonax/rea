import json
import sys
from screenshot import capture
from input_control import absolute, execute, plan

if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit('Usage: interact.py QMP_SOCKET SCREEN_PPM')
    sock, screen = sys.argv[1:]
    if screen == '--prime-pointer':
        execute(sock, [[absolute('x', 15000), absolute('y', 15000)],
                       [absolute('x', 16000), absolute('y', 16000)]])
        raise SystemExit(0)
    evidence = capture(sock, screen)
    if not evidence['nonuniform']:
        raise RuntimeError('Uniform screen')
    execute(sock, plan('tap', ['16384', '16384']) + plan('key', ['a']))
    print(json.dumps(evidence))
