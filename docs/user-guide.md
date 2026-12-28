# User guide

- [First steps](#first-steps)
- [Ready-made packages](#ready-made-packages)
- [Mac permissions](#mac-permissions)
- [Using another computer](#using-another-computer)
- [Copy and paste](#copy-and-paste)
- [Files](#files)
- [From an iPhone or Apple Watch](#from-an-iphone-or-apple-watch)
- [Who can connect](#who-can-connect)
- [Waking a computer](#waking-a-computer)
- [Language](#language)
- [Command line](#command-line)
- [Settings file](#settings-file)
- [Troubleshooting](#troubleshooting)

## First steps

1. Install [Tailscale](https://tailscale.com/download) on each computer and sign in with the same account.
2. [Install Eagle](../README.md#install) on each of them and open it.
3. They find each other within a few seconds. Press **Connect** on the one you want.

Turn on **Open at login** on computers you want to reach without touching them first.

![Eagle's main window](images/mac-window.jpg)

The main window has two parts:

| Section | What it shows |
| --- | --- |
| Your computers | Those that run Eagle, with their state. The folder button opens their files. |
| This computer | Who is connected here, and whether others may connect. |

**Names.** Each computer starts with its name in Tailscale. Use the pencil beside it to choose another one: Eagle, Finder and the Files app all use it, here only. Leave it empty to go back.

Gold always means that someone is connected, whatever accent color the system uses. The icon in the menu bar or top bar gets a dot in the same situation.

The icon's menu lists your computers with the state of each at the right, who is connected here, and **Allow connections**. On GNOME it comes from Eagle's own extension, which `linux.sh` installs and turns on; it appears after the next login. If you turn the extension off in the Extensions app, Eagle goes back to the usual tray icon.

![Eagle's menu in GNOME's top bar](images/ubuntu-menu.jpg)

## Ready-made packages

Each [release](https://github.com/lordjoaosouza/eagle/releases) has a `.dmg` for Macs with Apple silicon, and a `.deb` and a `.tar.gz` for 64-bit PCs with Linux. For anything else, [build it from the source](../README.md#install).

**On a Mac**, open the `.dmg` and drag Eagle to Applications. It is signed with an Apple developer certificate and checked by Apple, so macOS only asks once whether to open it. Version 0.1.0 was not: there, try once, then go to **System Settings → Privacy & Security** and press **Open Anyway**.

**On Ubuntu 24.04 or newer**, install the `.deb`, which brings what Eagle needs:

```bash
sudo apt install ./eagle_*_amd64.deb
```

Then open Eagle from the app list. For the menu in GNOME's top bar, log out and back in, and turn on Eagle's extension:

```bash
gnome-extensions enable eagle@lordjoaosouza.github.io
```

It needs GNOME 48 or newer; before that, Eagle uses the usual tray icon. If you had installed Eagle from the source or from the `.tar.gz`, remove `~/.local/bin/eagle` and `~/.local/share/applications/eagle.desktop`, which would be opened instead.

**On other systems with GNOME**, or without root, use the `.tar.gz`. It needs PipeWire's library, usually there already, and a glibc at least as new as the one of Ubuntu 24.04:

```bash
tar -xf eagle-*-linux-x86_64.tar.gz && ./eagle-*-linux-x86_64/packaging/linux.sh
```

It installs for your user only, and turns the extension on by itself.

### Updating

Once a day, Eagle asks GitHub whether there is a new version. When there is one, it says so in its menu and in its window, under **Updates**. Press **Update** there: Eagle downloads the package, checks it, replaces itself and opens again. Nothing is installed without you asking.

- **On a Mac**, screen recording and accessibility stay allowed. Coming from version 0.1.0, or from a copy that you built, they have to be [allowed once more](#mac-permissions), in front of the Mac. Until then nobody can see or control it from another computer, so do not make that change from afar on a Mac that you cannot reach.
- **On Ubuntu with the `.deb`**, the system asks for your password.
- **On Linux**, whoever is connected is cut off for a few seconds and comes back alone. Changes in the menu of GNOME's top bar show up after the next login.

To look right away, press **Check**, or run `eagle update`, which also installs what it finds. It works with `eagle serve` too. To stop the daily question, turn off **Tell me about new versions**.

Other computers do not have to be on the same version, only on the same protocol, which the [changelog](../CHANGELOG.md) tells. When it changes, update all of them.

A copy that you [built from the source](../README.md#install) and installed with the script is replaced by the ready-made package. If you signed it with your own certificate, Eagle refuses the package, because the signature is not yours: build the new version instead. The iPhone and Apple Watch apps are updated [from the source](../mobile/README.md#building).

Version 0.1.0 does not have this yet: install the next one by hand.

### Checking a download

Download `SHA256SUMS` from the same page into the same folder. On a Mac:

```bash
shasum -a 256 --check --ignore-missing SHA256SUMS
```

On Linux:

```bash
sha256sum --check --ignore-missing SHA256SUMS
```

Each file you downloaded has to say `OK`. This shows that it arrived whole. Who made it is shown by GitHub's signed statement, which exists only while the repository is public:

```bash
gh attestation verify eagle_*_amd64.deb --repo lordjoaosouza/eagle
```

## Mac permissions

macOS asks for each of these separately. Use the **Allow** buttons in Eagle's window.

| Permission | Without it |
| --- | --- |
| Screen recording | Others cannot see this Mac's screen |
| Accessibility | Others can see but not control |
| Paste from other apps | macOS asks on every copy |
| Local network | Finder shows a plain icon for Eagle, and **Wake** does not work |

macOS ties these permissions to who signed the app. The ready-made packages after 0.1.0 all have the same signature, so what you allow stays allowed after an update. A copy that you build without a certificate gets a new signature each time, and you need to allow them again after every build. Use Eagle's **Allow** button rather than the switch in System Settings: an entry left by an earlier build looks switched on but has no effect, and the button clears it first.

If you have a certificate, sign your copy with it to keep the permissions:

```bash
SIGN_IDENTITY="Apple Development: you@example.com" ./packaging/mac.sh --install
```

## Using another computer

![A session with an Ubuntu computer](images/hero.jpg)

The toolbar shows, from left to right:

- **Displays**, when the other computer has more than one: each one is drawn upright or on its side, as it is over there
- **Files**, which opens them in this computer's file manager
- **Sound**, on or off
- **Picture and keyboard**, with the options below

On Linux, the same controls are in a bar that floats over the picture and gets out of the way when you stop using it. It also has buttons for full screen and for disconnecting.

| Quality | Behavior |
| --- | --- |
| Automatic | Follows the speed of the network, up to 30 Mbps |
| Maximum | Follows it too, up to 90 Mbps. For local networks |
| Data saver | 20 frames per second, up to 2 Mbps |

![The Picture and keyboard menu](images/mac-options.jpg)

**Shortcuts.** Between a Mac and a PC, the left Command acts as Ctrl and the left Ctrl acts as Command, so Copy is the key you are used to. The keys on the right keep their own meaning. You can turn this off in the same menu.

**Full screen on a Mac.** Press the green button. To leave, move the pointer to the top of the screen and press it again.

**Virtual display.** When the other computer is a Mac, you can create a display the size of your window. It disappears when you remove it.

**When the connection ends.** The window stops showing the last picture and says what happened instead:

| Message | Meaning |
| --- | --- |
| The connection dropped | The network failed for a moment. Eagle tries again by itself. |
| Offline | The other computer did not answer: it is off, asleep or out of Tailscale. |
| Disconnected from the other side | Someone there ended the session, or that computer stopped allowing connections. |
| Could not connect | It answered but did not take the session, for example because Eagle is closed there. The reason is below. |

The last three have a **Try again** button.

![A session window saying that render-box is offline](images/mac-disconnected.jpg)

## Copy and paste

Copy on one computer and paste on the other, while the session window is in use.

- Text, HTML and images cross over by themselves, up to 32 MB in all.
- Files copied here are sent when you paste them there.
- When files are copied on the other computer, Eagle offers to bring them here. They go to Downloads, ready to paste.
- Entries that password managers mark as secret are never sent.

On a Mac you can also drag files onto the session window. They are saved in Downloads on the other side.

## Files

Press the folder button. The other computer's home folder opens in Finder or in the Files app, and you can copy, move, rename, delete and open things as on any disk.

![An Ubuntu computer in Finder](images/mac-files.jpg)

- Each computer appears in the sidebar under its own name, with the logo of its system, one below the other. Use the eject button to put one away.
- In Finder, a click on a computer shows its folder first: Finder does this for every server. Drag the open folder to **Favorites** to have one that opens directly.
- Deleting there is permanent. Nothing goes to the other computer's trash.
- A Mac may ask its owner for permission the first time someone opens its Desktop, Documents or Downloads.
- The disk goes away when Eagle quits. Open files are best closed before that.

## From an iPhone or Apple Watch

The iPhone app finds your computers on the tailnet and shows their screens and files. The Apple Watch app comes with it and works through the iPhone. The [mobile README](../mobile/README.md) tells how to install them and which gesture does what. On the computer, both appear as the iPhone, in **Who can connect** too.

## Who can connect

By default, every untagged device of your own Tailscale account, and nobody else. In **Who can connect**, switch off the ones that do not need access, such as a home server.

To stop everyone at once, turn off **Allow connections**. Whoever is connected is disconnected.

To let someone else in, share your computer with them in Tailscale and add their login to `allow_users` in the [settings file](#settings-file).

## Waking a computer

**Wake** appears for computers that are off or asleep and that Eagle has already met. It sends a Wake-on-LAN packet, so you need to be on the same local network, and the other computer must have this feature turned on in its firmware and system.

## Language

English or Portuguese, whichever comes first in the system's language list, or English when neither is there. On a Mac you can choose one just for Eagle in System Settings > General > Language & Region > Applications.

Messages that come from the other computer appear in the language of whoever reads them.

## Command line

| Command | Portuguese | What it does |
| --- | --- | --- |
| `eagle` | | Stays in the tray and shares this computer |
| `eagle window` | `janela` | Opens the main window |
| `eagle connect <computer>` | `conectar` | Opens another computer's screen |
| `eagle list` | `lista` | Shows the computers and who is connected |
| `eagle files <computer>` | `arquivos` | Opens its files in the file manager |
| `eagle send <computer> <files>` | `enviar` | Copies to its Downloads folder |
| `eagle update` | `atualizar` | Installs the newest version and opens Eagle again |
| `eagle serve` | `servir` | Shares without a tray icon |
| `eagle measure <computer> <seconds>` | `medir` | Prints frame rate, bandwidth and delay |

Both forms work in any language. `<computer>` is the name Tailscale gives it, or one of its Tailscale addresses.

## Settings file

`config.json` is in `~/Library/Application Support/Eagle` on a Mac and in `~/.config/eagle` on Linux. Quit Eagle before editing it.

| Key | Default | Meaning |
| --- | --- | --- |
| `share` | `true` | Accept connections |
| `blocked` | `[]` | Tailscale node ids of yours that may not connect |
| `allow_users` | `[]` | Tailscale logins of other people who may connect |
| `quality` | `"Auto"` | `"Auto"`, `"Max"` or `"Saver"` |
| `audio` | `true` | Play the other computer's sound |
| `smart_modifiers` | `true` | Swap Command and Ctrl between a Mac and a PC |
| `look_for_updates` | `true` | Ask GitHub once a day whether there is a new version |
| `names` | `{}` | Names chosen here for other computers, by Tailscale node id |

Eagle fills in `wake` and `known` by itself.

## Troubleshooting

**"On, but Eagle is closed".** The computer answers on Tailscale but Eagle does not. Open Eagle there. After an update, check that both run the same version.

**"Available through a relay".** Tailscale could not connect the two directly. It works, with more delay. `tailscale ping <computer>` helps to find out why.

**"View only".** The other Mac has not allowed accessibility. See [Mac permissions](#mac-permissions).

**The picture is slow.** Choose *Data saver*, then look at the numbers of `eagle measure <computer> 10`.

**"Could not open port 47110".** Another program, or another copy of Eagle, is using it.

**"Allow connections" turned itself off.** Eagle could not read its [settings file](#settings-file), usually after a mistake while editing it, so it no longer knows whom you blocked and lets nobody in. The next change made in Eagle starts a new file and keeps the old one as `config.json.unreadable`. Fix that one and put it back, or choose again who can connect.
