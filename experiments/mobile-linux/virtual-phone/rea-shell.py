import datetime
import os
import shutil
import subprocess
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
        self.terminal = None
        self.terminal_stopping = False
        self.recent = []
        self.current_page = None
        self.relative = Path('.')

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
        self.root = root
        window.set_child(root)
        status = Gtk.Box(spacing=12)
        self.status_clock = Gtk.Label()
        status.append(self.status_clock)
        offline = Gtk.Label(label='Offline  •  Virtual device')
        offline.set_hexpand(True)
        offline.set_halign(Gtk.Align.END)
        status.append(offline)
        quick = Gtk.Button(label='Quick settings')
        quick.connect('clicked', self.show_quick)
        status.append(quick)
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
        terminal_page = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16)
        terminal_page.append(Gtk.Label(label='Linux terminal', xalign=0))
        self.terminal_status = Gtk.Label(label='No active session', xalign=0, wrap=True)
        terminal_page.append(self.terminal_status)
        self.terminal_start = Gtk.Button(label='Open terminal')
        self.terminal_start.connect('clicked', self.start_terminal)
        terminal_page.append(self.terminal_start)
        self.terminal_stop = Gtk.Button(label='End terminal session')
        self.terminal_stop.connect('clicked', self.stop_terminal)
        terminal_page.append(self.terminal_stop)
        self.stack.add_named(terminal_page, 'terminal')
        self.file_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        file_scroll = Gtk.ScrolledWindow()
        file_scroll.set_child(self.file_box)
        self.stack.add_named(file_scroll, 'files')
        self.previous_cpu = None
        self.quick_page = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16)
        self.quick_page.append(Gtk.Label(label='Quick settings', xalign=0))
        self.quick_page.append(Gtk.Label(label='Network: disabled by virtual hardware', xalign=0, wrap=True))
        contrast = Gtk.CheckButton(label='High contrast')
        contrast.connect('toggled', self.change_contrast)
        self.quick_page.append(contrast)
        self.quick_page.append(Gtk.Label(label='Display and radio controls are not connected to hardware.', xalign=0, wrap=True))
        self.stack.add_named(self.quick_page, 'quick')
        self.recent_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        self.stack.add_named(self.recent_box, 'recent')
        nav = Gtk.Box(spacing=12, homogeneous=True)
        for label, callback in [('Back', self.go_back), ('Home', self.go_home), ('Recent', self.show_recent)]:
            button = Gtk.Button(label=label)
            button.connect('clicked', callback)
            nav.append(button)
        root.append(nav)
        self.overlay_return = None
        self.stack.set_visible_child_name('home')
        self.tick()
        GLib.timeout_add_seconds(1, self.tick)
        window.fullscreen()
        window.present()

    def tick(self):
        self.refresh_terminal()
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

    def refresh_terminal(self):
        if self.terminal is not None:
            code = self.terminal.poll()
            if code is not None:
                self.terminal = None
                self.terminal_stopping = False
                self.terminal_status.set_text(f'Terminal closed (exit {code}).')
        active = self.terminal is not None
        self.terminal_start.set_sensitive(not active)
        self.terminal_stop.set_sensitive(active and not self.terminal_stopping)

    def start_terminal(self, _):
        self.refresh_terminal()
        if self.terminal is not None:
            return
        if os.geteuid() == 0:
            self.terminal_status.set_text('Root terminal launch refused.')
            return
        try:
            self.terminal = subprocess.Popen(
                ['/usr/bin/foot', '--app-id=org.realinux.Terminal',
                 '--title=REA Terminal', '/bin/bash', '--noprofile', '--norc'],
                cwd=Path.home(), stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                start_new_session=True,
            )
            self.terminal_status.set_text('Terminal launched. Close its window or type exit to return.')
        except OSError as error:
            self.terminal_status.set_text(f'Terminal launch failed: {error}')
        self.refresh_terminal()

    def stop_terminal(self, _):
        self.refresh_terminal()
        if self.terminal is None or self.terminal_stopping:
            return
        self.terminal_stopping = True
        try:
            self.terminal.terminate()
        except ProcessLookupError:
            pass
        self.terminal_status.set_text('Ending terminal session…')
        GLib.timeout_add_seconds(3, self.force_terminal_stop, self.terminal)
        self.refresh_terminal()

    def force_terminal_stop(self, process):
        if self.terminal is process and process.poll() is None:
            try:
                process.kill()
            except ProcessLookupError:
                pass
        return GLib.SOURCE_REMOVE

    def do_shutdown(self):
        if self.terminal is not None and self.terminal.poll() is None:
            try:
                self.terminal.terminate()
                self.terminal.wait(timeout=1)
            except subprocess.TimeoutExpired:
                self.terminal.kill()
                self.terminal.wait()
            except ProcessLookupError:
                pass
        Gtk.Application.do_shutdown(self)

    def change_contrast(self, control):
        if control.get_active():
            self.root.add_css_class('high-contrast')
        else:
            self.root.remove_css_class('high-contrast')

    def show_overlay(self, name):
        current = self.stack.get_visible_child_name()
        if current not in ('quick', 'recent'):
            self.overlay_return = current
        self.stack.set_visible_child_name(name)

    def show_quick(self, _):
        self.show_overlay('quick')

    def show_recent(self, _):
        while self.recent_box.get_first_child():
            self.recent_box.remove(self.recent_box.get_first_child())
        self.recent_box.append(Gtk.Label(label='Recently opened views', xalign=0))
        if not self.recent:
            self.recent_box.append(Gtk.Label(label='No recent views'))
        for name, page in self.recent:
            button = Gtk.Button(label=name)
            button.connect('clicked', lambda _, n=name, p=page: self.open_page(n, p))
            self.recent_box.append(button)
        self.show_overlay('recent')

    def go_back(self, _):
        current = self.stack.get_visible_child_name()
        if current in ('quick', 'recent'):
            target = self.overlay_return or 'home'
            self.overlay_return = None
            self.stack.set_visible_child_name(target)
        elif current == 'files' and self.relative != Path('.'):
            self.show_files(self.relative.parent)
        else:
            self.go_home(None)

    def go_home(self, _):
        self.overlay_return = None
        self.current_page = None
        self.stack.set_visible_child_name('home')

    def update_settings(self, usage):
        disk = shutil.disk_usage('/')
        total, used = memory_info(Path('/proc/meminfo').read_text())
        cpu = 'Sampling…' if usage is None else f'{usage:.1f}%'
        self.details.set_text(f'Architecture: {os.uname().machine}\nKernel: {os.uname().release}\nCPU: {cpu}\nMemory: {used // 1024} / {total // 1024} MiB\nStorage free: {disk.free // (1024**2)} MiB\nSession: experimental / offline')

    def show_files(self, relative):
        self.relative = relative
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
        self.overlay_return = None
        self.current_page = page
        self.recent = [(n, p) for n, p in self.recent if n != name]
        self.recent.insert(0, (name, page))
        self.recent = self.recent[:8]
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
            self.refresh_terminal()
            self.stack.set_visible_child_name('terminal')
            return
        else:
            text = 'This application is planned and is not available yet.'
        self.details.set_text(text)
        self.stack.set_visible_child_name('detail')


if __name__ == '__main__':
    Shell().run()
