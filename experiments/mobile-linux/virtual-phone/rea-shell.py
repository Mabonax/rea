import datetime
import os
import shutil
from pathlib import Path
from shell_data import memory_info, cpu_sample, cpu_percent, list_home
import gi

gi.require_version('Gtk', '4.0')
from gi.repository import Gtk, Gdk, GLib

APPS = (
    ('Files', 'folder-symbolic', 'files'),
    ('Terminal', 'utilities-terminal-symbolic', 'terminal'),
    ('Settings', 'preferences-system-symbolic', 'settings'),
    ('Network', 'network-offline-symbolic', 'network'),
    ('Messages', 'mail-unread-symbolic', 'planned'),
    ('Phone', 'call-start-symbolic', 'planned'),
    ('Server', 'network-server-symbolic', 'planned'),
    ('Security', 'security-high-symbolic', 'planned'),
)


class Shell(Gtk.Application):
    def __init__(self):
        super().__init__(application_id='org.realinux.MobileShell')

    def do_activate(self):
        if self.get_active_window():
            self.get_active_window().present()
            return
        window = Gtk.ApplicationWindow(application=self, title='REA Linux Mobile')
        window.set_default_size(720, 1280)
        provider = Gtk.CssProvider()
        provider.load_from_path('/usr/local/share/rea/rea-shell.css')
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=20)
        root.add_css_class('shell')
        window.set_child(root)
        status = Gtk.Box(spacing=12)
        self.status_clock = Gtk.Label()
        status.append(self.status_clock)
        offline = Gtk.Label(label='Offline  •  Virtual device')
        offline.set_hexpand(True)
        offline.set_halign(Gtk.Align.END)
        status.append(offline)
        root.append(status)
        self.stack = Gtk.Stack()
        self.stack.set_vexpand(True)
        root.append(self.stack)
        home = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=24)
        self.clock = Gtk.Label(xalign=0)
        self.clock.add_css_class('clock')
        self.date = Gtk.Label(xalign=0)
        home.append(self.clock)
        home.append(self.date)
        banner = Gtk.Label(label='REA Linux Mobile\nDevelopment prototype', xalign=0)
        banner.add_css_class('panel')
        home.append(banner)
        grid = Gtk.Grid(column_spacing=12, row_spacing=12, column_homogeneous=True)
        grid.set_valign(Gtk.Align.END)
        grid.set_vexpand(True)
        for index, (name, icon, page) in enumerate(APPS):
            button = Gtk.Button()
            tile = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
            image = Gtk.Image.new_from_icon_name(icon)
            image.set_pixel_size(32)
            tile.append(image)
            tile.append(Gtk.Label(label=name))
            button.set_child(tile)
            button.connect('clicked', lambda _, n=name, p=page: self.open_page(n, p))
            grid.attach(button, index % 4, index // 4, 1, 1)
        home.append(grid)
        self.stack.add_named(home, 'home')
        page = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16)
        self.heading = Gtk.Label(xalign=0)
        self.heading.add_css_class('heading')
        page.append(self.heading)
        self.details = Gtk.Label(xalign=0, yalign=0, wrap=True, selectable=True)
        self.details.add_css_class('panel')
        scroll = Gtk.ScrolledWindow()
        scroll.set_vexpand(True)
        scroll.set_child(self.details)
        page.append(scroll)
        self.stack.add_named(page, 'detail')
        self.file_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        file_scroll = Gtk.ScrolledWindow()
        file_scroll.set_child(self.file_box)
        self.stack.add_named(file_scroll, 'files')
        self.previous_cpu = None
        self.current_page = None
        nav = Gtk.Button(label='Home')
        nav.connect('clicked', self.go_home)
        root.append(nav)
        self.tick()
        GLib.timeout_add_seconds(1, self.tick)
        window.fullscreen()
        window.present()

    def tick(self):
        now = datetime.datetime.now()
        self.clock.set_text(now.strftime('%H:%M'))
        self.status_clock.set_text(now.strftime('%H:%M'))
        self.date.set_text(now.strftime('%A, %d %B'))
        try:
            sample = cpu_sample(Path('/proc/stat').read_text())
            usage = cpu_percent(self.previous_cpu, sample)
            self.previous_cpu = sample
            if self.current_page == 'settings':
                self.update_settings(usage)
        except (OSError, ValueError, KeyError, IndexError):
            if self.current_page == 'settings':
                self.details.set_text('System counters unavailable.')
        return GLib.SOURCE_CONTINUE

    def go_home(self, _):
        self.current_page = None
        self.stack.set_visible_child_name('home')

    def update_settings(self, usage):
        disk = shutil.disk_usage('/')
        total, used = memory_info(Path('/proc/meminfo').read_text())
        cpu = 'Sampling…' if usage is None else f'{usage:.1f}%'
        self.details.set_text(f'Architecture: {os.uname().machine}\nKernel: {os.uname().release}\nCPU: {cpu}\nMemory: {used // 1024} / {total // 1024} MiB\nStorage free: {disk.free // (1024**2)} MiB\nSession: experimental / offline')

    def show_files(self, relative):
        while self.file_box.get_first_child():
            self.file_box.remove(self.file_box.get_first_child())
        self.file_box.append(Gtk.Label(label='Home / ' + str(relative), wrap=True))
        if relative != Path('.'):
            back = Gtk.Button(label='Parent folder')
            back.connect('clicked', lambda _: self.show_files(relative.parent))
            self.file_box.append(back)
        try:
            entries, truncated = list_home(Path.home(), relative)
            for name, directory, symlink in entries:
                if directory:
                    row = Gtk.Button(label='Folder: ' + name)
                    row.connect('clicked', lambda _, p=relative / name: self.show_files(p))
                else:
                    row = Gtk.Label(label=('Link: ' if symlink else 'File: ') + name, xalign=0, wrap=True)
                self.file_box.append(row)
            if truncated:
                self.file_box.append(Gtk.Label(label='Showing up to 200 entries.'))
            if not entries:
                self.file_box.append(Gtk.Label(label='No visible entries.'))
        except (OSError, ValueError):
            self.file_box.append(Gtk.Label(label='Directory unavailable.'))
        self.stack.set_visible_child_name('files')

    def open_page(self, name, page):
        self.current_page = page
        self.heading.set_text(name)
        if page == 'settings':
            try:
                self.update_settings(None)
            except (OSError, ValueError, KeyError):
                self.details.set_text('System counters unavailable.')
            self.stack.set_visible_child_name('detail')
            return
        elif page == 'files':
            self.show_files(Path('.'))
            return
        elif page == 'network':
            text = 'Virtual network disabled by the emulator configuration. Network management is not connected.'
        elif page == 'terminal':
            text = 'Terminal application is not integrated yet.'
        else:
            text = 'This application is planned and is not available yet.'
        self.details.set_text(text)
        self.stack.set_visible_child_name('detail')


if __name__ == '__main__':
    Shell().run()
