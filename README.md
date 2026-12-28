<div align="center">
  <img src="assets/app-256.png" width="112" alt="">
  <h1>Eagle</h1>
  <p><strong>Control your computers from one another, inside your own tailnet.</strong><br>
  A native Rust app for macOS and Ubuntu. No browser, no account, no server in the middle.</p>
  <p>
    <a href="#install">Install</a> ·
    <a href="docs/user-guide.md">User guide</a> ·
    <a href="docs/security.md">Security</a> ·
    <a href="docs/architecture.md">Architecture</a> ·
    <a href="docs/decisions.md">Decisions</a> ·
    <a href="docs/development.md">Development</a>
  </p>
</div>

![A remote Ubuntu desktop in an Eagle window on a Mac, next to Eagle's main window](docs/images/hero.jpg)

<sub>Images in this documentation are drawings that use the app's own words, not screenshots. The computers and files in them are made up: studio-mac is connected to ubuntu-desk, travel-air is available and render-box is off.</sub>

Every computer runs the same small program. It lives in the menu bar or GNOME's top bar, lists your other computers with the icon of each system, shows who is connected, and opens their screens in a window. Connections travel only over [Tailscale](https://tailscale.com), and only your own devices are let in.

## How it works

1. Install [Tailscale](https://tailscale.com/download) and Eagle on each computer.
2. Each copy of Eagle finds the others in your tailnet by itself.
3. Press **Connect**, or pick the computer from Eagle's menu.

## Features

- **Remote screen** with hardware video (HEVC or H.264), up to 60 frames per second, at a quality that follows the network
- **Every display** of the other computer, one click apart
- **Mouse, scrolling and keyboard**, with Command acting as Ctrl on a PC and Ctrl as Command on a Mac
- **Copy and paste** text, HTML, images and files, in both directions
- **Files** of the other computer in Finder or GNOME Files, like any other disk
- **Sound** from the other computer
- **Wake** computers that are asleep on the same local network
- **Virtual display** the size of your window, when the other side is a Mac
- **Automatic reconnection** when the network drops
- **English and Portuguese**, following the language of each system

## A native app on both systems

On a Mac, the main window and the session toolbar are made of the system's own controls, with Liquid Glass on macOS 26 and later.

| Main window | Menu bar |
| --- | --- |
| ![Eagle's main window on a Mac](docs/images/mac-window.jpg) | ![Eagle's menu in the Mac menu bar](docs/images/mac-menu.jpg) |

During a session, one menu holds the picture quality and the keyboard. When the other computer goes away, the window says why and offers to try again.

| Picture and keyboard | Disconnected |
| --- | --- |
| ![The Picture and keyboard menu in a session with an Ubuntu computer](docs/images/mac-options.jpg) | ![A session window saying that render-box is offline](docs/images/mac-disconnected.jpg) |

On Ubuntu, Eagle follows your GNOME preferences: accent color, light or dark, font and icon theme. The other computer's files open in the Files app.

![Eagle and the Files app on Ubuntu](docs/images/ubuntu.jpg)

In the top bar, Eagle's own GNOME Shell extension draws the same menu as on a Mac: the logo of each computer, its name, and its state at the right.

![Eagle's menu in GNOME's top bar](docs/images/ubuntu-menu.jpg)

On a Mac, they open in Finder.

![The files of an Ubuntu computer in Finder](docs/images/mac-files.jpg)

## Requirements

| | macOS | Linux |
| --- | --- | --- |
| System | macOS 14 or later | GNOME on Wayland (developed on Ubuntu) |
| Network | Tailscale, signed in | Tailscale, signed in |
| To build | Rust 1.95+, Xcode command line tools | Rust 1.95+, `gcc`, `libpipewire-0.3-dev`, `libclang` |

Install Eagle on each computer you want to use. The [releases page](https://github.com/lordjoaosouza/eagle/releases) has a `.dmg` for the Mac and a `.deb` for Ubuntu ([how to install and check them](docs/user-guide.md#ready-made-packages)). From then on, Eagle [updates itself](docs/user-guide.md#updating) when you ask. The steps below build it from the source.

## Install

```bash
git clone https://github.com/lordjoaosouza/eagle.git
cd eagle
```

On a Mac:

```bash
./packaging/mac.sh --install
```

Then open Eagle and press **Allow** for screen recording and accessibility. Without them, other computers cannot see or control this Mac. [More about Mac permissions](docs/user-guide.md#mac-permissions).

On Linux, without root:

```bash
./packaging/linux.sh
```

Then open Eagle from the app list. On GNOME, the script also installs and turns on Eagle's extension for the top bar menu. The first time, it shows up after you log out and back in; until then, Eagle uses the usual tray icon.

## Command line

```bash
eagle list                     # computers, and who is connected
eagle connect ubuntu-desk      # open its screen
eagle files ubuntu-desk        # open its files in the file manager
eagle send ubuntu-desk a.pdf   # copy to its Downloads folder
```

On a Mac the program is at `~/Applications/Eagle.app/Contents/MacOS/eagle`. The [user guide](docs/user-guide.md#command-line) has the full list.

## iPhone and Apple Watch

An app for the iPhone, in [`mobile`](mobile/README.md), shows the screen of each computer, controls it with touch and the keyboard, plays its sound and opens its files. It is built with Expo and speaks the same protocol, only inside the tailnet. It looks for your computers on the tailnet by itself, and asks for an address only when it finds none.

![The list of computers and a session with an Ubuntu computer in the iPhone app](docs/images/iphone.jpg)

It brings an app for the Apple Watch, which shows the screen and controls it: pointer, click, zoom and scroll with the Digital Crown, dictation and a few keys. It goes through the iPhone, since there is no Tailscale for the watch.

![The list of computers, the whole screen of an Ubuntu computer and a part of it up close in the Apple Watch app](docs/images/watch.jpg)

## Security in short

- Eagle listens **only on this computer's Tailscale addresses**, on TCP port 47110. Nothing is opened to the local network or the internet.
- Every connection is checked against Tailscale. By default, only untagged devices signed in with your own account get in.
- Traffic is encrypted end to end by Tailscale's WireGuard. There is no Eagle server and no telemetry. Once a day Eagle asks GitHub whether there is a new version, which you can turn off, and it only installs one when you say so.

Someone who gets in has the same power as you sitting at the keyboard, so block the devices that do not need it. Read the [security model](docs/security.md).

## Status and limits

Eagle is young (0.1) and used mostly between a Mac and an Ubuntu computer. These parts exist but have had little or no real-world testing: controlling a Mac from Linux, copying images, waking computers and the virtual display.

- Hardware video on Linux has only been tried on an AMD graphics card. Intel cards use the same interface and should work, but nobody has checked. Without a card that can do it, Eagle encodes H.264 on the processor.
- On Linux, only GNOME on Wayland is supported. GNOME itself blocks access while the screen is locked, so Eagle keeps it from locking during a session.
- On a Mac, you cannot type the password on the lock screen from another computer.
- There is no version for Windows. The iPhone and Apple Watch apps are new and have been tested mostly in Apple's simulators.
- Both computers must run versions with the same protocol. [Update](docs/user-guide.md#updating) them together.

## License

[MIT](LICENSE). The packages come with the licenses of the libraries inside them, in `THIRD-PARTY.txt`.

System logos are from [Simple Icons](https://simpleicons.org) (CC0); the trademarks belong to their owners. Eagle is not affiliated with Tailscale.

Thanks to [TailRemote](https://github.com/LewisOrton/tailremote), by Lewis Orton, for the inspiration: it showed how well a remote desktop inside a tailnet can work.
