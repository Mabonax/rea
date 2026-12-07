"""The shell's supported views and explicitly unavailable shortcuts."""
from dataclasses import dataclass


@dataclass(frozen=True)
class App:
    name: str
    icon: str
    page: str
    category: str


APPS = (
    App('Files', 'folder-symbolic', 'files', 'Utilities'),
    App('Terminal', 'utilities-terminal-symbolic', 'terminal', 'Utilities'),
    App('Settings', 'preferences-system-symbolic', 'settings', 'System'),
    App('Network', 'network-offline-symbolic', 'network', 'System'),
    App('Messages', 'mail-unread-symbolic', 'planned', 'Communications'),
    App('Phone', 'call-start-symbolic', 'planned', 'Communications'),
    App('Server', 'network-server-symbolic', 'planned', 'System'),
    App('Security', 'security-high-symbolic', 'planned', 'System'),
)
DOCK = ('Phone', 'Messages', 'Files', 'Terminal', 'Settings')


def search(query='', category='All'):
    words = query.casefold().split()
    return tuple(app for app in APPS if (category == 'All' or category == app.category)
                 and all(word in f'{app.name} {app.category}'.casefold() for word in words))
