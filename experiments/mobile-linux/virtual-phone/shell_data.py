"""Read-only system and home-directory information for the prototype."""
import os
from pathlib import Path
from itertools import islice


def memory_info(text):
    fields = {}
    for line in text.splitlines():
        name, sep, value = line.partition(':')
        if sep and name in ('MemTotal', 'MemAvailable'):
            parts = value.split()
            if len(parts) != 2 or parts[1] != 'kB':
                raise ValueError('Unexpected memory unit')
            fields[name] = int(parts[0])
    total, available = fields['MemTotal'], fields['MemAvailable']
    if not 0 <= available <= total or total <= 0:
        raise ValueError('Invalid memory counters')
    return total, total - available


def cpu_sample(text):
    fields = text.splitlines()[0].split()
    if fields[0] != 'cpu' or len(fields) < 9:
        raise ValueError('Missing aggregate CPU counters')
    values = [int(x) for x in fields[1:9]]
    if min(values) < 0:
        raise ValueError('Negative CPU counter')
    return sum(values), values[3] + values[4]


def cpu_percent(previous, current):
    if previous is None:
        return None
    total = current[0] - previous[0]
    idle = current[1] - previous[1]
    if total <= 0 or not 0 <= idle <= total:
        return None
    return 100 * (total - idle) / total


def list_home(home, relative=Path('.')):
    home = Path(home).resolve(strict=True)
    relative = Path(relative)
    if relative.is_absolute() or '..' in relative.parts:
        raise ValueError('Invalid home-relative path')
    current = home
    for part in relative.parts:
        current = current / part
        if current.is_symlink():
            raise ValueError('Symbolic link navigation disabled')
    if not current.resolve(strict=True).is_relative_to(home):
        raise ValueError('Outside home')
    with os.scandir(current) as entries:
        visible = (entry for entry in entries if not entry.name.startswith('.'))
        selected = list(islice(visible, 201))
        result = [(entry.name, entry.is_dir(follow_symlinks=False), entry.is_symlink()) for entry in selected[:200]]
    return sorted(result, key=lambda item: (not item[1], item[0].casefold())), len(selected) > 200
