import stat
import tempfile
import unittest
from pathlib import Path

from preferences import load_theme, save_theme


class PreferenceTests(unittest.TestCase):
    def test_atomic_round_trip_and_private_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'rea-mobile' / 'preferences.json'
            save_theme(path, 'light')
            save_theme(path, 'high-contrast')
            self.assertEqual(load_theme(path), 'high-contrast')
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
            self.assertEqual(list(path.parent.iterdir()), [path])

    def test_reject_invalid_data_and_large_values(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'preferences.json'
            self.assertEqual(load_theme(path), 'dark')
            for data in ('[]', '{}', 'xyz', '{"theme":"unexpected"}', '{"theme":[]}', ' ' * 5000):
                path.write_text(data)
                self.assertEqual(load_theme(path), 'dark')
            with self.assertRaises(ValueError):
                save_theme(path, 'neutral')
