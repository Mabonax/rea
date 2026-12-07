import struct

EVENT = struct.Struct('@llHHi')

class Evidence:
    def __init__(self):
        self.down = set()
        self.completed = set()

    def feed(self, source, record):
        _, _, kind, code, value = EVENT.unpack(record)
        expected = {'keyboard': 30, 'tablet': 272}
        if kind != 1 or expected.get(source) != code:
            return
        if value == 1:
            self.down.add(source)
        elif value == 0 and source in self.down:
            self.completed.add(source)
            self.down.remove(source)

    @property
    def ready(self):
        return self.completed == {'keyboard', 'tablet'}


def main():
    import os
    import selectors
    import time
    from pathlib import Path
    evidence = Evidence()
    devices = {}
    with selectors.DefaultSelector() as selector:
        try:
            for event in sorted(Path('/sys/class/input').glob('event*')):
                name = (event / 'device/name').read_text().strip().lower()
                if 'virtio' not in name:
                    continue
                source = 'keyboard' if 'keyboard' in name else 'tablet' if 'tablet' in name else None
                if source is None:
                    continue
                if source in devices:
                    raise RuntimeError('Ambiguous virtual input device')
                fd = os.open('/dev/input/' + event.name, os.O_RDONLY | os.O_NONBLOCK | os.O_CLOEXEC)
                devices[source] = fd
                selector.register(fd, selectors.EVENT_READ, source)
            if set(devices) != {'keyboard', 'tablet'}:
                raise RuntimeError('Missing virtual keyboard or tablet')
            print('\nREA_GRAPHICS_INPUT_READY', flush=True)
            deadline = time.monotonic() + 30
            while not evidence.ready:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise TimeoutError('Expected input not received')
                for selected, _ in selector.select(remaining):
                    data = os.read(selected.fd, EVENT.size * 64)
                    if not data or len(data) % EVENT.size:
                        raise RuntimeError('Invalid evdev read')
                    for offset in range(0, len(data), EVENT.size):
                        evidence.feed(selected.data, data[offset:offset+EVENT.size])
            print('\nREA_GRAPHICS_INPUT_DELIVERED', flush=True)
        finally:
            for fd in devices.values():
                os.close(fd)


if __name__ == '__main__':
    main()
