import datetime
import os
import shutil
import subprocess
from pathlib import Path
from shell_data import memory_info, cpu_sample, cpu_percent, list_home
import gi

gi.require_version('Gtk', '4.0')
from gi.repository import Gtk, Gdk, GLib

from app_registry import APPS, DOCK, search
from notifications import Notifications
from preferences import THEMES, config_path, load_theme, save_theme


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
        status.add_css_class('status-bar')
        self.status_clock = Gtk.Label()
        status.append(self.status_clock)
        offline = Gtk.Label(label='Offline  •  Virtual device')
        offline.set_hexpand(True)
        offline.set_halign(Gtk.Align.END)
        status.append(offline)
        quick = Gtk.Button(label='Quick settings')
        quick.connect('clicked', self.show_quick)
        self.notice_button = Gtk.Button(label='Notifications')
        self.notice_button.connect('clicked', self.show_notifications)
        status.append(self.notice_button)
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
        spacer = Gtk.Box(vexpand=True)
        home.append(spacer)
        drawer_button = Gtk.Button(label='Applications')
        drawer_button.connect('clicked', lambda _: self.show_overlay('drawer'))
        home.append(drawer_button)
        dock = Gtk.Box(spacing=6, homogeneous=True)
        for name in DOCK:
            dock.append(self.app_button(next(app for app in APPS if app.name == name), False))
        home.append(dock)
        self.stack.add_named(home, 'home')
        drawer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        self.search_entry = Gtk.SearchEntry(placeholder_text='Search applications')
        self.search_entry.connect('search-changed', lambda _: self.refresh_drawer())
        drawer.append(self.search_entry)
        keyboard_toggle = Gtk.Button(label='Show or hide search keyboard')
        keyboard_toggle.connect('clicked', lambda _: self.keyboard.set_visible(not self.keyboard.get_visible()))
        drawer.append(keyboard_toggle)
        self.keyboard = Gtk.Grid(column_homogeneous=True, column_spacing=4, row_spacing=4, visible=False)
        drawer.append(self.keyboard)
        self.keyboard_mode = 'letters'
        self.keyboard_shift = False
        self.refresh_keyboard()
        self.category = Gtk.DropDown.new_from_strings(['All', *sorted({app.category for app in APPS})])
        self.category.connect('notify::selected', lambda *_: self.refresh_drawer())
        drawer.append(self.category)
        self.drawer_grid = Gtk.Grid(column_spacing=8, row_spacing=8, column_homogeneous=True)
        drawer.append(Gtk.ScrolledWindow(vexpand=True, child=self.drawer_grid))
        self.stack.add_named(drawer, 'drawer')
        self.refresh_drawer()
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
        themes = Gtk.DropDown.new_from_strings(['Dark', 'Light', 'High contrast'])
        self.preferences = config_path()
        selected_theme = load_theme(self.preferences)
        themes.set_selected(THEMES.index(selected_theme))
        self.apply_theme(selected_theme)
        themes.connect('notify::selected', self.change_theme)
        self.quick_page.append(themes)
        self.theme_status = Gtk.Label(xalign=0)
        self.quick_page.append(self.theme_status)
        self.quick_page.append(Gtk.Label(label='Display and radio controls are not connected to hardware.', xalign=0, wrap=True))
        self.stack.add_named(self.quick_page, 'quick')
        notice_panel = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        notice_panel.append(Gtk.Label(label='Notifications', xalign=0))
        quiet = Gtk.CheckButton(label='Do Not Disturb')
        quiet.connect('toggled', lambda widget: setattr(self.notices, 'quiet', widget.get_active()))
        notice_panel.append(quiet)
        clear = Gtk.Button(label='Clear all')
        clear.connect('clicked', self.clear_notifications)
        notice_panel.append(clear)
        self.notice_rows = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        notice_panel.append(Gtk.ScrolledWindow(vexpand=True, child=self.notice_rows))
        self.stack.add_named(notice_panel, 'notifications')
        self.notices = Notifications(self.get_dbus_connection(), self.render_notifications)
        self.render_notifications()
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

    def app_button(self, app, unavailable_label=True):
        button = Gtk.Button()
        tile = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=5)
        image = Gtk.Image.new_from_icon_name(app.icon)
        image.set_pixel_size(24)
        tile.append(image)
        tile.append(Gtk.Label(label=app.name))
        if app.page == 'planned' and unavailable_label:
            tile.append(Gtk.Label(label='Unavailable'))
        button.set_child(tile)
        button.set_sensitive(app.page != 'planned')
        button.set_tooltip_text('Unavailable in this preview' if app.page == 'planned' else app.name)
        button.connect('clicked', lambda _: self.open_page(app.name, app.page))
        return button

    def refresh_drawer(self):
        while self.drawer_grid.get_first_child():
            self.drawer_grid.remove(self.drawer_grid.get_first_child())
        category = self.category.get_selected_item().get_string()
        results = search(self.search_entry.get_text(), category)
        if not results:
            self.drawer_grid.attach(Gtk.Label(label='No matching applications'), 0, 0, 3, 1)
        for index, app in enumerate(results):
            self.drawer_grid.attach(self.app_button(app), index % 3, index // 3, 1, 1)

    def change_theme(self, control, _property):
        selected = control.get_selected()
        if selected >= len(THEMES):
            return
        theme = THEMES[selected]
        self.apply_theme(theme)
        try:
            save_theme(self.preferences, theme)
        except OSError:
            self.theme_status.set_text('Theme applied for this session')

    def apply_theme(self, theme):
        for other in THEMES[1:]:
            self.root.remove_css_class(other)
        if theme != THEMES[0]:
            self.root.add_css_class(theme)

    def refresh_keyboard(self):
        while self.keyboard.get_first_child():
            self.keyboard.remove(self.keyboard.get_first_child())
        layouts = {
            'letters': ('qwertyuiop', 'asdfghjkl', 'zxcvbnm'),
            'numbers': ('1234567890',),
            'symbols': ('!@#$%&*?', '-_+=:./'),
        }
        for row, keys in enumerate(layouts[self.keyboard_mode]):
            for col, key in enumerate(keys):
                value = key.upper() if self.keyboard_shift else key
                button = Gtk.Button(label=value)
                button.add_css_class('keyboard-key')
                button.connect('clicked', lambda _, text=value: self.type_search(text))
                self.keyboard.attach(button, col, row, 1, 1)
        for col, (label, action) in enumerate([
            ('ABC', lambda: self.set_keyboard('letters')),
            ('123', lambda: self.set_keyboard('numbers')),
            ('Symbols', lambda: self.set_keyboard('symbols')),
            ('Shift', self.shift_keyboard),
            ('Space', lambda: self.type_search(' ')),
            ('Backspace', lambda: self.type_search(None)),
            ('Enter', lambda: self.keyboard.set_visible(False)),
            ('Hide', lambda: self.keyboard.set_visible(False)),
        ]):
            button = Gtk.Button(label=label)
            button.add_css_class('keyboard-key')
            button.connect('clicked', lambda _, callback=action: callback())
            self.keyboard.attach(button, col % 5 * 2, 4 + col // 5, 2, 1)

    def set_keyboard(self, mode):
        self.keyboard_mode = mode
        self.keyboard_shift = False
        self.refresh_keyboard()

    def shift_keyboard(self):
        self.keyboard_shift = not self.keyboard_shift
        self.refresh_keyboard()

    def type_search(self, text):
        value = self.search_entry.get_text()
        if len(value) < 128 or text is None:
            self.search_entry.set_text(value[:-1] if text is None else value + text)

    def clear_notifications(self, _):
        for ident in tuple(self.notices.items):
            self.notices.dismiss(ident)

    def show_notifications(self, _):
        self.notices.unread.clear()
        self.render_notifications()
        self.show_overlay('notifications')

    def render_notifications(self):
        unread = len(self.notices.unread)
        self.notice_button.set_label(f'Notifications ({unread})' if unread else 'Notifications')
        while self.notice_rows.get_first_child():
            self.notice_rows.remove(self.notice_rows.get_first_child())
        if not self.notices.items:
            self.notice_rows.append(Gtk.Label(label='No notifications', xalign=0))
        for ident, notice in reversed(self.notices.items.items()):
            row = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
            row.add_css_class('panel')
            message = f'{notice.application} · {notice.received}\n{notice.summary}\n{notice.body}'
            row.append(Gtk.Label(label=message, wrap=True, xalign=0))
            dismiss = Gtk.Button(label='Dismiss')
            dismiss.connect('clicked', lambda _, key=ident: self.notices.dismiss(key))
            row.append(dismiss)
            self.notice_rows.append(row)

    def show_overlay(self, name):
        current = self.stack.get_visible_child_name()
        if current not in ('quick', 'recent', 'notifications'):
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
        if current in ('quick', 'recent', 'notifications'):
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
