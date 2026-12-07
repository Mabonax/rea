"""Bounded, plain-text notifications on the shell's session bus."""
from collections import OrderedDict
from dataclasses import dataclass
from datetime import datetime

from gi.repository import Gio, GLib

SERVICE = 'org.freedesktop.Notifications'
PATH = '/org/freedesktop/Notifications'
XML = """<node><interface name="org.freedesktop.Notifications">
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<method name="GetServerInformation"><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/></method>
<method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="a{sv}" direction="in"/><arg type="i" direction="in"/><arg type="u" direction="out"/></method>
<method name="CloseNotification"><arg type="u" direction="in"/></method>
<signal name="NotificationClosed"><arg type="u"/><arg type="u"/></signal>
</interface></node>"""


@dataclass(frozen=True)
class Notice:
    sender: str
    application: str
    summary: str
    body: str
    received: str


def plain(value, limit):
    return ''.join(char for char in value[:limit] if char.isprintable() or char == '\n')


class Notifications:
    def __init__(self, connection, changed):
        self.connection = connection
        self.changed = changed
        self.items = OrderedDict()
        self.unread = set()
        self.quiet = False
        self.next_id = 1
        self.node = Gio.DBusNodeInfo.new_for_xml(XML)
        self.registration = connection.register_object(PATH, self.node.interfaces[0], self.dispatch, None, None)
        self.owner = Gio.bus_own_name_on_connection(connection, SERVICE, Gio.BusNameOwnerFlags.DO_NOT_QUEUE, None, None)

    def dismiss(self, ident, reason=2):
        if self.items.pop(ident, None) is not None:
            self.unread.discard(ident)
            self.connection.emit_signal(None, PATH, SERVICE, 'NotificationClosed', GLib.Variant('(uu)', (ident, reason)))
        self.changed()

    def dispatch(self, connection, sender, path, interface, method, parameters, invocation):
        if method == 'GetCapabilities':
            invocation.return_value(GLib.Variant('(as)', (['body'],)))
        elif method == 'GetServerInformation':
            invocation.return_value(GLib.Variant('(ssss)', ('REA', 'REA Linux Mobile', '0.3', '1.2')))
        elif method == 'CloseNotification':
            ident = parameters.get_child_value(0).get_uint32()
            if ident not in self.items or self.items[ident].sender != sender:
                invocation.return_dbus_error(SERVICE + '.InvalidId', 'Unknown notification')
                return
            self.dismiss(ident, 3)
            invocation.return_value(None)
        elif method == 'Notify':
            application = parameters.get_child_value(0).get_string()
            replaces = parameters.get_child_value(1).get_uint32()
            summary = parameters.get_child_value(3).get_string()
            body = parameters.get_child_value(4).get_string()
            if replaces in self.items and self.items[replaces].sender == sender:
                ident = replaces
            else:
                ident = self.next_id
                while ident in self.items:
                    ident = ident % 4294967295 + 1
                self.next_id = ident % 4294967295 + 1
            self.items[ident] = Notice(sender, plain(application, 64), plain(summary, 160),
                                       plain(body, 512), datetime.now().strftime('%H:%M'))
            self.items.move_to_end(ident)
            if not self.quiet:
                self.unread.add(ident)
            if len(self.items) > 32:
                self.dismiss(next(iter(self.items)), 4)
            invocation.return_value(GLib.Variant('(u)', (ident,)))
            self.changed()
