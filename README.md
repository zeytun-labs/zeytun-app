<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Zeytun app icon" width="96" height="96">

# Zeytun

**App-aware network control for your desktop.**

Understand your connections. Decide how they're routed.

Free and open source.

[![Status: Beta](https://img.shields.io/badge/status-beta-6B8F71)](https://github.com/zeytun-labs/zeytun-app/releases) [![macOS: available](https://img.shields.io/badge/macOS-available-black?logo=apple)](#platforms) [![Windows: available](https://img.shields.io/badge/Windows-available-0078D4?logo=windows)](#platforms) [![Linux: available](https://img.shields.io/badge/Linux-available-FCC624?logo=linux&logoColor=black)](#platforms) [![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-green)](LICENSE)

[Features](#features) · [Get started](#get-started) · [Support development](#support)

<br/>

<img src="docs/assets/demo.gif" alt="Turning Zeytun on, answering a new connection from Discord, and seeing the new rule and monthly usage" width="760">

</div>

---

## Your traffic, your rules

Zeytun brings connection visibility and routing decisions into one place. Inspect the traffic it handles, review the available app and destination details, and choose how connections are routed.

Build rules around the apps and destinations that matter to you, use temporary rules for short-lived changes, and decide what happens when a connection matches no rule.

## Features

### 🔎 Understand what is connecting

**Activity** lists the apps using your network right now, with their speed, their traffic, and the websites they talk to. Open **Connections** for each connection's destination and route, and make a rule from any app or connection without starting from an empty form.

Activity shows traffic handled by Zeytun. What it captures depends on how you turn Zeytun on, and app information is not available for every connection.

### 🎯 Give each app the right route

Create **Rules** for apps, websites, and IP ranges, and send matching traffic through a server, direct, or nowhere at all. Zeytun reads the list from the top and uses the first match. Use a temporary rule when a change should expire instead of becoming permanent.

Rules can change while Zeytun is on. Existing connections are closed so the next ones use the new rules; this is not an interruption-free switch.

### ✋ Decide when no rule matches

Turn on **Ask about new connections** and Zeytun holds a new TCP connection that no rule covers while you choose: through a server, direct, or block. Your answer becomes a rule for that app or website, for an hour, a day, until restart, or always.

Questions have a time limit. If you do not answer, the connection goes the usual way; this is not a default-deny firewall.

### 📊 See where your data goes

**Usage** shows each month by day, app, website, and server group, and how much went through a server or direct. **Reports** sums up what happened overnight and looks back at your month.

### Keep the rest of your setup together

- **Servers and groups** — add servers or a subscription, then pick one yourself, use the fastest, fall back when one stops, or share traffic between several.
- **DNS** — set DNS servers, rules for particular websites, and local hosts alongside your routing rules.
- **Three ways to turn on** — **System Proxy** for browsers and most apps, **TUN** for all apps, or **Proxy only** for apps you set up yourself.

## Get started

### Platforms

Zeytun is a cross-platform desktop app: one Tauri interface on top of a sing-box–based network core.

| Platform | Status |
|---|---|
| macOS · Apple Silicon (`arm64`) | **Available** — download from [Releases](https://github.com/zeytun-labs/zeytun-app/releases) or [Homebrew](#from-installation-to-your-first-route-macos) |
| Windows · x64 | **Available** — download the `-setup.exe` from [Releases](https://github.com/zeytun-labs/zeytun-app/releases) ([steps](#installing-on-windows)) |
| Linux · x64 | **Available** — `.AppImage` or `.deb` from [Releases](https://github.com/zeytun-labs/zeytun-app/releases) ([steps](#installing-on-linux)) |
| macOS · Intel | Not yet built |

> [!NOTE]
> Zeytun is in beta. Expect rough edges, and follow [Releases](https://github.com/zeytun-labs/zeytun-app/releases) for new builds. On a platform without a published build, you can [build from source](CONTRIBUTING.md#development-setup).

### From installation to your first route (macOS)

1. Download the Apple Silicon `.dmg` from Releases and move **Zeytun.app** to **Applications**, or install it with [Homebrew](https://github.com/zeytun-labs/homebrew-tap):
   ```bash
   brew tap zeytun-labs/tap
   brew trust zeytun-labs/tap
   brew install --cask zeytun
   ```
   Zeytun updates itself either way. `brew uninstall --zap --cask zeytun` also removes the TUN core in `/Library/Application Support/Zeytun`.
2. Open Zeytun. These beta builds are not Apple-notarized, so macOS may block the first launch. If you trust the source, approve the app in **System Settings → Privacy & Security → Open Anyway**, or clear quarantine in Terminal:
   ```bash
   xattr -cr /Applications/Zeytun.app
   ```
### Installing on Windows

1. Download `Zeytun_<version>_x64-setup.exe` from Releases and run it. It installs for your account only, so it does not ask for administrator permission.
2. These beta builds are not code-signed yet, so Windows SmartScreen may say it protected your PC. If you trust the source, choose **More info → Run anyway**.
3. Continue from step 3 below. TUN needs administrator permission on Windows: Zeytun offers to open itself again as administrator when you choose it.

Zeytun updates itself on Windows too. To remove it, use **Settings → Apps → Installed apps → Zeytun → Uninstall**.

### Installing on Linux

Builds are for x86_64 with glibc (Ubuntu 22.04, Debian 12, Fedora 39 or newer, and similar).

- **AppImage** (any distribution, updates itself): download `Zeytun_<version>_amd64.AppImage`, then
  ```bash
  chmod +x Zeytun_*_amd64.AppImage
  ./Zeytun_*_amd64.AppImage
  ```
  If it does not start, install FUSE 2 (`sudo apt install libfuse2t64` on Ubuntu 24.04, `libfuse2` on older releases).
- **Debian/Ubuntu package**: `sudo apt install ./Zeytun_<version>_amd64.deb`. Install a newer `.deb` the same way to update; the in-app updater is only for the AppImage.

**System Proxy** changes the desktop's own proxy setting, on GNOME-based desktops (GNOME, Cinnamon, MATE, Budgie) and on KDE Plasma. Apps that ignore it, and other desktops, need **TUN**. The first time you choose TUN, your system asks for your password once per Zeytun version: Zeytun copies its core to `/opt/zeytun` and gives only that copy network permissions. To remove it later, run `sudo rm -rf /opt/zeytun`.

### After installing (every platform)

3. Paste the link your provider gave you on **Home**, or add servers later in **Servers**. To move from another computer, import a `.zeytun.json` file from the profile menu.
4. On **Home**, choose **By rules** to follow your rules, or **All traffic** to send everything through the server. **Direct** sends nothing through it, and a profile always opens in **Direct** when you switch to it.
5. Below the power button, choose **System Proxy** for browsers and most apps, **TUN** for all apps, or **Proxy only** for apps you set up yourself. TUN needs administrator permission. Then press the power button.
6. Open **Activity** to see what your apps connect to and make rules from it.

Some changes need a restart of the connection; Zeytun shows a **Restart** button when they do. To be asked about new connections, turn on **Ask about new connections** under **Settings → Network** and use **By rules**.

### Core and country data

Release builds include the network core and a DB-IP Country Lite database; no separate core download is required. The core is updated with the app.

Country lookups for IP details and flags use the bundled database until a downloaded update is available. **Settings → Network** offers a manual update and an optional startup check; a current bundled database is not downloaded again. Updates are validated and stored in app data, leaving the app bundle unchanged. Country-based routing uses separate rule sets, not this display database.

## Help and feedback

Found a bug or have a use case the app does not cover? [Open an issue](https://github.com/zeytun-labs/zeytun-app/issues) with your operating system and version, Zeytun version, and steps to reproduce it.

Remove subscription URLs, proxy credentials, and identifying network details from screenshots and logs. For security concerns, follow the [private reporting guidance](CONTRIBUTING.md#security) instead of posting exploit details publicly.

## Support

☕ Zeytun is free to use. If it makes your daily setup easier, an optional donation helps support development. Donations are not required to use the app.

Use the repository's **Sponsor** button or one of the addresses below. Make sure the asset and network match before sending.

| Network | Address |
|---|---|
| Bitcoin | `bc1q2a7aywmekl3kmqzw9t5rg5ds643avetnymg5n6` |
| TRON (TRX, USDT) | `TPEtVbd7rrguo9KjfDvBfPZnqsiURY1fp7` |
| TON | `UQADcpf4-JT_4vrR17DntsHH0Ryj0o2LBycr3iEyGu7L8WVK` |
| Solana (SOL, USDT) | `5wHu7Zra6SbeEmbJbx79ixdnhjoWhfqwQCFjeBcSKZcz` |
| EVM (ETH, BSC, Arbitrum, Base, Polygon) | `0x1308E77d3C332F862A3cE87eeA8CfAFF019e90A3` |

A star, a useful bug report, or a contribution helps too.

## For developers

Clone this public repository, install the [prerequisites](CONTRIBUTING.md#prerequisites), then run:

```bash
make setup   # Dependencies, pre-commit hook, public core, and GeoIP
make dev     # Isolated Zeytun Dev app + Vite
```

For frontend-only work use `make setup-web`. Run `make help` for build/check commands.
The pre-commit hook prepares and checks the frontend, including generated CSP hashes.
See [CONTRIBUTING.md](CONTRIBUTING.md#development-setup) for the full workflow.

The network engine is [zeytun-core](https://github.com/zeytun-labs/zeytun-core); proxy-link conversion is provided by [zeytun-config](https://github.com/zeytun-labs/zeytun-config).

## License

[GPL-3.0](LICENSE).

The network engine is a derivative of [sing-box](https://github.com/SagerNet/sing-box), also under GPLv3.
