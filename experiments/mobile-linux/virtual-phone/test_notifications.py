import unittest
from collections import OrderedDict
from types import SimpleNamespace

try:
    from notifications import GLib, Notifications
except ModuleNotFoundError as error:
    if error.name != 'gi':
        raise
    Notifications = None


@unittest.skipIf(Notifications is None, 'PyGObject is required for notification protocol tests')
class NotificationTests(unittest.TestCase):
    def setUp(self):
        self.server = Notifications.__new__(Notifications)
        self.signals = []
        self.server.connection = SimpleNamespace(emit_signal=lambda *args: self.signals.append(args))
        self.server.changed = lambda: None
        self.server.items = OrderedDict()
        self.server.unread = set()
        self.server.quiet = False
        self.server.next_id = 1

    def call(self, sender, method, params):
        result = []
        invocation = SimpleNamespace(return_value=result.append,
                                     return_dbus_error=lambda *args: result.append(args))
        self.server.dispatch(None, sender, None, None, method, params, invocation)
        return result[0]

    def notify(self, sender=':1.5', replacement=0, body='example'):
        params = GLib.Variant('(susssasa{sv}i)', ('Client', replacement, '', 'Example',
                                               body, ['ignored'], {}, 0))
        return self.call(sender, 'Notify', params).unpack()[0]

    def test_only_sender_can_replace_and_close(self):
        first = self.notify()
        second = self.notify(':1.6', first)
        self.assertNotEqual(first, second)
        self.assertEqual(self.notify(':1.5', first), first)
        params = GLib.Variant('(u)', (first,))
        self.assertIsInstance(self.call(':1.6', 'CloseNotification', params), tuple)
        self.assertIn(first, self.server.items)
        self.assertIsNone(self.call(':1.5', 'CloseNotification', params))
        self.assertNotIn(first, self.server.items)

    def test_plain_text_bound_and_quiet_mode(self):
        self.server.quiet = True
        for _ in range(40):
            last = self.notify(body='a' * 510 + '\x1b\u202e' + 'b' * 10)
        self.assertEqual(len(self.server.items), 32)
        self.assertEqual(len(self.server.items[last].body), 510)
        self.assertFalse(self.server.unread)
        self.assertEqual(len(self.signals), 8)
