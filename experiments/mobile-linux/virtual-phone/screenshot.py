#!/usr/bin/env python3
"""Capture a QEMU display via a trusted local QMP socket."""
import json
import os
from pathlib import Path
import socket
import tempfile
import time


def capture(sock_path, destination):
    destination = Path(destination).absolute()
    if destination.exists() or destination.is_symlink():
        raise FileExistsError(destination)
    deadline = time.monotonic() + 10
    with tempfile.TemporaryDirectory(prefix='rea-screen-', dir=destination.parent) as work:
        image = Path(work) / 'screen.ppm'
        with socket.socket(socket.AF_UNIX) as sock:
            sock.settimeout(10)
            sock.connect(str(sock_path))
            with sock.makefile('rb') as stream:
                def receive():
                    sock.settimeout(max(0.001, deadline - time.monotonic()))
                    if time.monotonic() >= deadline:
                        raise TimeoutError('QMP deadline')
                    line = stream.readline(65537)
                    if not line or len(line) > 65536 or not line.endswith(b'\n'):
                        raise ValueError('Invalid QMP record')
                    return json.loads(line)

                if 'QMP' not in receive():
                    raise ValueError('Missing QMP greeting')
                for ident, command in enumerate(({'execute': 'qmp_capabilities'},
                        {'execute': 'screendump', 'arguments': {'filename': str(image)}}), 1):
                    command['id'] = ident
                    sock.sendall(json.dumps(command).encode() + b'\n')
                    while True:
                        reply = receive()
                        if 'event' in reply:
                            continue
                        if reply.get('id') != ident or 'return' not in reply or 'error' in reply:
                            raise ValueError('QMP command rejected: ' + str(reply))
                        break
        with image.open('rb') as file:
            if file.readline(32) != b'P6\n':
                raise ValueError('Expected binary PPM')
            width, height = map(int, file.readline(64).split())
            if not (1 <= width <= 4096 and 1 <= height <= 4096) or file.readline(32) != b'255\n':
                raise ValueError('Invalid PPM dimensions or depth')
            pixels = file.read(width * height * 3 + 1)
            if len(pixels) != width * height * 3:
                raise ValueError('Invalid pixel length')
        os.link(image, destination)
        return {'width': width, 'height': height, 'nonuniform': any(pixels[i:i+3] != pixels[:3] for i in range(3, len(pixels), 3))}


if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('socket')
    parser.add_argument('output')
    args = parser.parse_args()
    print(json.dumps(capture(args.socket, args.output)))
