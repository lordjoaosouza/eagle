# Architecture

One binary plays every role: tray icon, host, viewer and command line.

```mermaid
flowchart LR
  subgraph A["This computer"]
    W["Session window<br>(one process each)"]
    G["Agent<br>(tray, host, main window on a Mac)"]
    C["Command line"]
    X["Top bar extension<br>(GNOME Shell)"]
    F["Finder / GNOME Files"]
    D["Local disk server<br>NFS or WebDAV"]
    W -- "Unix socket" --> G
    C -- "Unix socket" --> G
    X -- "Unix socket" --> G
    F -- "127.0.0.1" --> D
    G --- D
  end
  subgraph B["Another computer"]
    H["Agent<br>(host)"]
  end
  W == "session, TCP 47110 over Tailscale" ==> H
  D == "file operations" ==> H
```

- The **agent** stays in the background. It listens for connections, follows the state of your other computers, and owns the tray icon. On a Mac it also owns the main window.
- Each **session window** is a separate process, so a problem in one does not affect the others or the sharing of this computer.
- Windows and commands talk to the agent with one line of JSON (`Cmd`) and get its whole state back (`Snapshot`).
- On GNOME, the tray menu is drawn by Eagle's own Shell extension ([`packaging/gnome`](../packaging/gnome/extension.js)), because the AppIndicator extension can only put one icon at the end of each item. It asks the agent for the menu already laid out and translated (`Menu`), and keeps a second connection open (`Watch`) that gets an empty line whenever something changes. While the extension holds the name `dev.eagle.Panel` on the session bus, the agent leaves out its StatusNotifierItem; if the extension is turned off, the icon comes back.

## Protocol

Defined in [`src/proto`](../src/proto). Each connection is a TCP stream:

1. Six magic bytes, `\0EAGLE`, then a version exchange. Versions must match.
2. A `Hello`, which says what the connection is for.
3. Messages in [postcard](https://docs.rs/postcard) format, each preceded by its length.

| `Hello` | Purpose |
| --- | --- |
| `Info` | Name, system and who is connected. Used to follow the state of each computer |
| `Session` | Video, sound, pointer, input and small clipboard content |
| `ClipPush`, `ClipPull` | Clipboard content above 128 KB |
| `Download`, `Upload` | Whole files and folders |
| `Disk` | File operations, one after the other, for the file manager |
| `Computers` | This computer and the others it knows to run Eagle, with their addresses. For the iPhone app, which finds one of them and learns the rest from it |

Anything large gets its own connection, so it does not delay video or input.

Keys travel as Linux evdev codes, which name positions on the keyboard rather than characters. Texts meant for people travel in both languages (`Msg`), and the reader's side picks one.

The format is positional, and the iPhone app reads and writes it by hand. [`src/proto/contract.rs`](../src/proto/contract.rs) pins the exact bytes of every message, and [`ContractTests.swift`](../mobile/modules/eagle/ios/Tests/ContractTests.swift) pins the same bytes on the phone's side. New variants go at the end of their enum.

## Video

```mermaid
flowchart LR
  S["Screen capture"] --> P["Pacer"] --> E["Hardware encoder"] --> N(("Tailscale")) --> V["Hardware decoder"] --> R["wgpu"]
  N -. "delay and speed" .-> P
```

| | macOS | Linux |
| --- | --- | --- |
| Capture | ScreenCaptureKit | Mutter ScreenCast through PipeWire, in DMA-BUF |
| Encode | VideoToolbox | VA-API, with OpenH264 as the fallback |
| Decode | VideoToolbox | libavcodec, loaded when available |
| Input | CGEvent | Mutter RemoteDesktop |
| Sound | ScreenCaptureKit | PipeWire |

[`Pacer`](../src/media/pacer.rs) decides when to encode a frame and [`RateController`](../src/media/rate.rs) at which bitrate. Both are pure logic without input or output: the time is an argument, so their tests simulate a network. The VA-API encoder ([`encode/vaapi`](../src/platform/linux/encode/vaapi/mod.rs)) writes the headers of the video itself: the tables in `h264.rs` and `hevc.rs` use the names of the standards, and `layout.rs` has the structures of libva, checked against its headers by tests. Once movement stops, the last frame is encoded a few more times so that text becomes sharp. The pointer is sent apart from the picture and drawn by the viewer, which makes it feel immediate.

## Files

The file manager of each system speaks the protocol it handles best, with a server on `127.0.0.1` ([`src/disk`](../src/disk)):

- **macOS: NFS 3.** It mounts without extensions or an administrator password. The system's WebDAV client was tried first and froze while mounting. Eagle calls `mount` itself instead of using `mount_nfs`, because only then can it choose the name of the server Finder lists. The logo beside it comes from a device model declared in `packaging/Info.plist`, which Eagle announces through Bonjour while the disk is open, on the interface that never leaves this Mac.
- **Linux: WebDAV**, which GNOME Files mounts by itself. GNOME's mounter would name the disk after its address and give it a generic icon, and it says both only once, when it registers the disk on the session bus. So Eagle starts that mounter itself, on a bus connection that passes through Eagle, and fills in the name and the logo in that one message ([`gvfs.rs`](../src/disk/dav/gvfs.rs), [`relay.rs`](../src/disk/dav/relay.rs)). If anything there fails, Eagle mounts the usual way.

Both turn each request into a `DiskOp` for the other computer. Listings are cached for a few seconds because file managers ask about the same folder repeatedly. Finder's bookkeeping files (`.DS_Store`, `._*`) stay in memory and never reach the other computer. New content is written to a temporary file and then renamed, so a transfer that fails leaves no half file in place of a good one.

## iPhone and Apple Watch

```mermaid
flowchart LR
  subgraph W["Apple Watch"]
    R["Watch app"]
  end
  subgraph I["iPhone"]
    A["Eagle"]
    C["Swift core"]
    A --- C
  end
  H["Computer<br>(host)"]
  R == "what the hand does<br>WatchConnectivity" ==> C
  C == "still pictures, when asked" ==> R
  C == "session, TCP 47110 over Tailscale" ==> H
```

- The **iPhone** is one more viewer. Its Swift core speaks the protocol, opens the video and reads files; the pages are Expo and SwiftUI. It finds the computers by asking Tailscale's resolver for names and then one of them for the rest (`Computers`).
- The **watch** never reaches the tailnet. It asks the iPhone, which opens an ordinary session in the background, cuts the part of the screen the watch shows and answers with a small JPEG.

The [mobile README](../mobile/README.md) says where each part is.

## Interface

| | macOS | Linux |
| --- | --- | --- |
| Tray | `NSStatusItem`, with logos and states lined up at the right | Eagle's GNOME Shell extension; StatusNotifierItem when it is not running |
| Main window | AppKit, in the agent | egui, following GNOME preferences |
| Session controls | `NSToolbar` | Floating bar in egui |
| Picture | wgpu on Metal | wgpu on Vulkan |

## Code

It is one crate, because everything ships as one program and nothing in it is reused elsewhere. Modules are split by responsibility, and dependencies point one way, with no cycles (arrows that others imply are left out):

```mermaid
flowchart TD
  CLI["cli"] --> TRAY["tray"] --> UI["ui"] --> AGENT["agent"]
  AGENT --> HOST["host"] & CLIENT["client"] & DISK["disk"] & UPDATE["update"]
  DISK --> CLIENT
  HOST --> ACCESS["access"]
  HOST & CLIENT & DISK --> TRANSFER["transfer"] & PLATFORM["platform"]
  UPDATE --> PLATFORM & CONFIG
  ACCESS --> CONFIG["config"] & TAILNET["tailnet"]
  PLATFORM --> MEDIA["media"]
  TRANSFER & CONFIG & TAILNET & MEDIA --> PROTO["proto"]
```

| Layer | Path | Responsibility |
| --- | --- | --- |
| Entry | `src/main.rs`, `src/cli/` | Reads the arguments and runs one command |
| Interface | `src/tray/` | Tray icon and menu of each system, and the Mac's main window |
| | `src/ui/shell/` | A native window: events, GPU surface, egui and repainting |
| | `src/ui/viewer/`, `src/ui/hub/` | The session window, and the main window on Linux |
| Application | `src/agent/` | The background process: what the commands do, the state it publishes, the menu's content |
| | `src/host/` | The sharing side: listeners, connections, sessions, streaming and file operations |
| | `src/client/` | The viewing side: connection, reconnection, decoding, clipboard |
| | `src/disk/` | The other computer's files as a disk: `nfs/` for Finder, `dav/` for GNOME Files |
| | `src/update/` | Finding a new version on GitHub, downloading and checking it. Each system installs it in `src/platform/` |
| Rules | `src/access.rs` | Who may connect |
| | `src/computers.rs` | Which computer a name means, and which run Eagle |
| | `src/media/` | Pacing, bitrate, quality limits, Opus and jitter buffer |
| | `src/keys.rs` | Key codes and the Command/Ctrl translation |
| Infrastructure | `src/proto/` | Messages, framing and handshake |
| | `src/tailnet/` | The local Tailscale daemon, and dialing inside the tailnet |
| | `src/config.rs`, `src/transfer/` | Settings file; sending and receiving whole files |
| | `src/platform/` | What each system does its own way |
| Support | `src/i18n.rs`, `src/log.rs`, `src/logos.rs`, `src/percent.rs` | Languages, messages for the log, logos, address encoding |

- **The agent does not know the tray.** It gets an `Interface` with the callbacks it needs, so `eagle serve` runs it without any.
- **`platform/mac` and `platform/linux` export the same names**, listed at the top of each `mod.rs`. The rest of the program calls `platform::…` and never asks which system it is on, except where the interfaces themselves differ. The traits of what outlives a call (`Video`, `Input`, `Clipboard`, `Sink`) are in `src/platform/mod.rs`.
- **`access::authorize` is a pure function** of the Tailscale status, the settings and an address, and the only place that decides who gets in.

Outside `src`:

| Path | Contents |
| --- | --- |
| `packaging/` | Build, install and package scripts, icons, and the GNOME Shell extension (`gnome/`) |
| `scripts/` | The checks, the version and the licenses. See [Development](development.md#checks) and [Releasing](releasing.md) |
| `mobile/` | iPhone app (Expo), with the protocol in Swift, and Apple Watch app (SwiftUI). See their [README](../mobile/README.md) |

The reasons behind the less obvious parts are in [Decisions](decisions.md).
