import json
import socket
import time


def absolute(axis, value):
    if axis not in ('x', 'y') or type(value) is not int or not 0 <= value <= 32767:
        raise ValueError('Invalid absolute pointer coordinate')
    return {'type': 'abs', 'data': {'axis': axis, 'value': value}}


def button(down):
    return {'type': 'btn', 'data': {'button': 'left', 'down': down}}


def key(code, down):
    if code not in ('ret', 'esc', 'tab', 'space', 'backspace', 'up', 'down', 'left', 'right') and not (len(code) == 1 and code in 'abcdefghijklmnopqrstuvwxyz0123456789'):
        raise ValueError('Unsupported key')
    return {'type': 'key', 'data': {'key': {'type': 'qcode', 'data': code}, 'down': down}}


def plan(action, values):
    if action == 'tap' and len(values) == 2:
        x, y = map(int, values)
        return [[absolute('x', x), absolute('y', y)], [button(True)], [button(False)]]
    if action == 'swipe' and len(values) == 4:
        x, y, end_x, end_y = map(int, values)
        start = [absolute('x', x), absolute('y', y)]
        absolute('x', end_x); absolute('y', end_y)
        return [start, [button(True)]] + [[absolute('x', x + (end_x-x)*i//10), absolute('y', y + (end_y-y)*i//10)] for i in range(1, 11)] + [[button(False)]]
    if action == 'key' and len(values) == 1:
        return [[key(values[0], True)], [key(values[0], False)]]
    raise ValueError('Invalid action or arguments')


def execute(path, batches):
    deadline = time.monotonic() + 10
    with socket.socket(socket.AF_UNIX) as sock:
        sock.settimeout(10)
        sock.connect(path)
        with sock.makefile('rb') as stream:
            def receive():
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise TimeoutError('QMP deadline')
                sock.settimeout(remaining)
                line = stream.readline(65537)
                if not line or len(line) > 65536 or not line.endswith(b'\n'):
                    raise ValueError('Invalid QMP record')
                return json.loads(line)

            def command(ident, name, args=None):
                message = {'execute': name, 'id': ident}
                if args is not None:
                    message['arguments'] = args
                sock.sendall(json.dumps(message).encode() + b'\n')
                while True:
                    reply = receive()
                    if 'event' in reply:
                        continue
                    if reply.get('id') != ident or 'return' not in reply or 'error' in reply:
                        raise ValueError('QMP command rejected')
                    return

            if 'QMP' not in receive():
                raise ValueError('Missing QMP greeting')
            command(0, 'qmp_capabilities')
            for ident, events in enumerate(batches, 1):
                command(ident, 'input-send-event', {'events': events})
                time.sleep(0.03)


if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser(description='Send pointer or key events to a trusted local QEMU VM')
    parser.add_argument('socket')
    parser.add_argument('action', choices=['tap', 'swipe', 'key'])
    parser.add_argument('values', nargs='+')
    args = parser.parse_args()
    execute(args.socket, plan(args.action, args.values))
    print('QMP accepted input commands; guest delivery not verified')
