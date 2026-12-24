# Installing Billwright

All files are on the [releases page](https://github.com/fabwaseem/billwright/releases). Download them from nowhere else.

The installers are **not signed**, because signing certificates cost money every year. Your system therefore warns you. Check the file first, then decide.

## Check your download

Each release has a file `SHA256SUMS.txt`. The line for your file must match what your computer calculates:

| System  | Command                                                      |
| ------- | ------------------------------------------------------------ |
| Windows | `Get-FileHash .\Billwright_0.1.0_x64-setup.exe` (PowerShell) |
| Linux   | `sha256sum Billwright_0.1.0_amd64.AppImage`                  |
| macOS   | `shasum -a 256 Billwright_0.1.0_aarch64.dmg`                 |

If it differs, delete the file and download it again.

## Windows

1. Start the installer. If a blue window says that Windows protected your PC, press **More info**, then **Run anyway**.
2. It installs for your user only and needs no administrator.
3. If Microsoft Edge WebView2 is missing, the installer downloads it from Microsoft. Windows 11 already has it.

Remove it under **Settings > Apps**. Your books stay unless you choose to delete the app's data.

## Linux

- **AppImage:** `chmod +x Billwright_0.1.0_amd64.AppImage`, then start it.
- **Debian, Ubuntu:** `sudo apt install ./Billwright_0.1.0_amd64.deb`
- **Fedora:** `sudo dnf install ./Billwright-0.1.0-1.x86_64.rpm`

It needs WebKitGTK 4.1. The packages bring it in by themselves.

## macOS

1. Open the `.dmg` and drag Billwright to **Applications**.
2. Open it. macOS says that it cannot check the app. Press **Done**.
3. Go to **System Settings > Privacy & Security**, scroll down and press **Open Anyway**.

Linux and macOS builds are only built and started automatically. No person has tried them yet. Reports are very welcome.

## Where your books are

| System  | Folder                                                 |
| ------- | ------------------------------------------------------ |
| Windows | `%LOCALAPPDATA%\app.billwright.desktop`                |
| Linux   | `~/.local/share/app.billwright.desktop`                |
| macOS   | `~/Library/Application Support/app.billwright.desktop` |

**Settings > Books and backup** opens this folder, makes a backup and restores one. Make a backup before you install a new version.
