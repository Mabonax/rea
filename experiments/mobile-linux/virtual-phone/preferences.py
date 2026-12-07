"""Small shell preferences in the user's XDG configuration directory."""
import json
import os
from pathlib import Path
import tempfile

THEMES = ('dark', 'light', 'high-contrast')
MAX_BYTES = 4096


def config_path():
    xdg = os.environ.get('XDG_CONFIG_HOME')
    parent = Path(xdg) if xdg and os.path.isabs(xdg) else Path.home() / '.config'
    return parent / 'rea-mobile' / 'preferences.json'


def load_theme(path):
    try:
        with path.open('rb') as stream:
            data = stream.read(MAX_BYTES + 1)
        if len(data) > MAX_BYTES:
            return THEMES[0]
        fields = json.loads(data)
        if isinstance(fields, dict) and fields.get('theme') in THEMES:
            return fields['theme']
    except (OSError, ValueError):
        pass
    return THEMES[0]


def save_theme(path, theme):
    if theme not in THEMES:
        raise ValueError('Unrecognized theme')
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(mode='w', encoding='utf-8', dir=path.parent, delete=False) as stream:
        try:
            json.dump({'theme': theme}, stream)
            stream.flush()
            os.fsync(stream.fileno())
            os.replace(stream.name, path)
        finally:
            Path(stream.name).unlink(missing_ok=True)
