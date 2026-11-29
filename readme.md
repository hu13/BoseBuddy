# QCBuddy

Control Bose headphones from the **Windows system tray or macOS menu bar**. See battery and firmware, switch connected devices, and adjust supported noise cancellation and EQ settings without opening the phone app.

QCBuddy is developed in this fork of [anmolsdua/BoseBuddy](https://github.com/anmolsdua/BoseBuddy). It brings the original project's Bluetooth controller to a shared Rust core with a Tauri and React interface for Windows and macOS.

[Microsoft Store](https://apps.microsoft.com/detail/9mv0frdxq7l3?hl=en-US&gl=KY) · [Download releases](https://github.com/hu13/BoseBuddy/releases) · [Changelog](windows/CHANGELOG.md) · [Report an issue](https://github.com/hu13/BoseBuddy/issues)

<p align="center">
  <img src="docs/qcbuddy-windows.png" width="359" alt="QCBuddy on Windows showing connected devices, noise-control modes, equalizer presets, and sidetone controls">
  <br>
  <em>QCBuddy on Windows. Available controls vary by headset model and firmware.</em>
</p>

## Features

- Battery status in the tray or menu bar, plus the connected headset's firmware version.
- Paired-device list with connect, disconnect, and switch actions.
- Multipoint controls and a choice of which device to disconnect when both audio slots are occupied.
- Quiet/Aware and editable noise profiles on supported models.
- **QC35 High, Low, and Off ANC controls**, using the levels advertised by the headset.
- Equalizer presets, sidetone, and other controls where supported.
- Signed automatic updates for the GitHub-distributed Windows and macOS apps.
- Local diagnostics and a command-line interface built on the same core.

## Compatibility

QCBuddy has been tested with **QC45** and **QC35** headphones. QC35 ANC switching has been verified on firmware **3.0.3**; that headset reports High, Low, and Off, not Medium or Quiet/Aware profiles.

Features depend on the model and firmware. Unsupported noise and EQ controls are hidden; QC35 does not get a custom-profile editor. Other Bose models may share the protocol, but full compatibility is not guaranteed. The original BoseBuddy project's hardware findings are preserved in the [archived README](archive/README.md).

Pair the headphones with your computer using its Bluetooth settings and connect them before using QCBuddy. Keep the headphones powered on and within range. QCBuddy manages one headset at a time.

## Install

Install QCBuddy for Windows from the Microsoft Store, or choose a published release for your platform from the [releases page](https://github.com/hu13/BoseBuddy/releases). Draft releases are not offered by automatic updates.

### Windows

1. Install from the [official Microsoft Store listing](https://apps.microsoft.com/detail/9mv0frdxq7l3?hl=en-US&gl=KY), or download `QCBuddy_<version>_x64-setup.exe` from GitHub Releases and run it.
2. Pair and connect the headphones in Windows Bluetooth settings.
3. Launch QCBuddy and click its tray icon; it may be in the tray overflow.

The GitHub EXE installer is not Windows code-signed, so SmartScreen may ask for confirmation. The `.msix` attachment is an **unsigned Microsoft Store submission package** for Partner Center, with Store identity configuration required; use the Store listing or EXE for a normal installation.

### macOS

1. Download `QCBuddy_<version>_universal.dmg` for Apple silicon or Intel.
2. Open the DMG and drag **QC Buddy** into **Applications**.
3. Launch it, allow Bluetooth access, and connect your headphones in macOS Bluetooth settings.
4. Click the menu bar icon to open QCBuddy. If needed, click **Connect** in the app.

For an ad-hoc-signed release blocked by Gatekeeper, use **System Settings → Privacy & Security → Open Anyway** after attempting to launch it.

### Updates

Choose **Check for updates** from QCBuddy's menu. When an update is available, choose **Install and restart**. Update packages are signature-verified before installation; this is separate from operating-system code signing. Microsoft Store packages use the Store's update mechanism.

## Troubleshooting

- **Headphones aren't connected:** check power and the computer's Bluetooth connection, then click **Connect**. If two other devices occupy the audio slots, free a slot first.
- **Controls are missing:** the headset may not support that feature. QC35 uses discrete ANC levels rather than Quiet/Aware profiles.
- **Another controller is running:** quit other Bose controller apps before retrying; they can hold the Bluetooth control channel.
- **An update fails:** retry from the menu, or install the published installer/DMG manually.

For a bug report, include the app version, operating system, headset model, firmware, and relevant log lines:

| Platform | Log file |
| --- | --- |
| Windows | `%LOCALAPPDATA%\QC Buddy\QCBuddy.log` |
| macOS | `~/Library/Application Support/QC Buddy/QCBuddy.log` |

Logs can contain device names and Bluetooth addresses. Remove personal details before posting them in a public issue.

## Build and contribute

The cross-platform QCBuddy code lives under `windows/` for historical reasons.

- [App setup and build instructions](windows/app/README.md): Rust, Node, and platform build tools.
- [Core and CLI documentation](windows/core/README.md): Bluetooth protocol, controller, and terminal commands.
- [Release workflow](windows/RELEASING.md): Windows installer/MSIX, universal macOS builds, and update feeds.
- [Hardware checklist](windows/HARDWARE-CHECKLIST.md): checks against real headphones.

With the prerequisites installed:

```sh
git clone https://github.com/hu13/BoseBuddy.git
cd BoseBuddy/windows/app
npm ci
npm run tauri dev
```

The original Swift macOS app remains in `Sources/` and `Resources/`. Its documentation is preserved in [archive/README.md](archive/README.md); QCBuddy's app and shared core are in `windows/app/` and `windows/core/`.

## Privacy

Headphone control runs locally over Bluetooth and requires no Bose account. QCBuddy keeps settings, presets, and diagnostic logs locally. Automatic update checks and downloads contact GitHub; headphone control does not depend on a cloud service.

## Origins and credits

- **[anmolsdua/BoseBuddy](https://github.com/anmolsdua/BoseBuddy)** — the original project this repository forks. QCBuddy's controller and macOS integration build on its work. The [original project website](https://bosebuddy.com/) and [support page](https://buymeacoffee.com/buddiapps) belong to that upstream project.
- **[aaronsb/bosectl](https://github.com/aaronsb/bosectl)** — BMAP reverse engineering for QC Ultra and QuietComfort.
- **[MadEyez/quietrebellion](https://github.com/MadEyez/quietrebellion)** — Android and Windows ports referenced by the original project.
- **[Gadgetbridge](https://gadgetbridge.org/gadgets/headphones/bose/)** — Bose multipoint management reference.
- **[danielgjackson/noisecancel](https://github.com/danielgjackson/noisecancel)** — reference for QC35 discrete noise-cancellation commands.

Thanks to the original BoseBuddy/BoseBar contributors and the community documenting Bose's Bluetooth protocol. The previous README, including its original credits, is retained in the archive.

QCBuddy is independent of Bose. Bose and QuietComfort are trademarks of Bose Corporation.

## Support QCBuddy

If QCBuddy is useful to you, you can [buy me a coffee](https://buymeacoffee.com/hu13) to support its development. Contributions are optional—QCBuddy is free and open source.

<a href="https://buymeacoffee.com/hu13"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me A Coffee" height="40" width="145"></a>

## License

[MIT](LICENSE). The original copyright and license notice are preserved.
