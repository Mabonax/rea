# VP-05.2 live system information and file browsing

Settings samples aggregate CPU counters once per second, excluding guest
counters already counted in user/nice, and displays memory used as
MemTotal minus MemAvailable, plus actual root storage free. The file page
supports read-only directory navigation within the home directory, skips
hidden entries, does not follow symbolic links, and limits each listing to
200 entries. This is a UI convenience, not a filesystem security boundary
against concurrent changes. No file opening, editing, deletion or terminal
execution is implemented. Baseline guest profile is unchanged.

Run model tests with:

    cd experiments/mobile-linux/virtual-phone
    python3 -m unittest -v test_shell_data

Tests added but not executed in this change. GTK4 and ARM64 runtime remain
unverified. Rebuild the virtual-phone image to install the new module.
