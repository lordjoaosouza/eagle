# Decisions

The source has no explanatory comments: names and types say what the code does. This page keeps what they cannot say, which is why some of it is the way it is. Read the section of an area before changing it, and update it in the same commit.

## Network and access

- **The magic bytes `\0EAGLE`** are valid in neither HTTP nor TLS, so a web page cannot make a browser speak the protocol.
- **Session ids** also authorize the side connections of a session (large clipboard content), so they are unguessable, change on every run, and are only accepted from the device that opened the session. They have 52 bits because the GNOME extension reads them as JavaScript numbers.
- **Clipboard content above 128 KB** gets its own connection so that it cannot stall video or input.
- **Clipboard and pasted files are announced, not sent.** Files may be huge, so they travel only when pasted, and stay in a staging folder for three days, so what was copied on a Friday can still be pasted on Monday.
- **`Hello::Computers`** exists for viewers that cannot ask Tailscale, such as phones.
- **A refused connection is closed without a single byte.** A stranger learns nothing, not even that Eagle is there.
- **Frames are acknowledged after decoding**, so a slow viewer slows the host down instead of lagging behind.
- **Reading a message grows its buffer with what arrives** instead of trusting the announced length.
- **An unreadable `config.json` turns sharing off.** The list of blocked devices cannot be known, so nobody gets in until the file is fixed.
- **`config::update`** is the only way to change the settings. Windows are separate processes that write to the same file, so each change locks it, starts from what is there and replaces the file at once.

## Video

- **Low-latency rate control** is not available on every Mac. Whatever encoder the system chooses is the fallback.
- **The Mac hands over every picture its screen shows.** The pacer decides what is sent, and a late frame is worse than a spare one.
- **The sound of the Mac is captured without pictures.** ScreenCaptureKit takes one anyway and complains in the system log that nobody wants it, so it is asked for one an hour.
- **A still picture is sent again for a while, at half the pace.** Each time the encoder spends its bits on what was still blurred. With 1 Mbps for a page of text in Full HD, twenty-four times took it from unreadable to clear, and with 8 Mbps the first was already sharp. Repeats of a sharp picture cost almost nothing.
- **The bitrates come from a page of text scrolling in Full HD**, compared with the original. From 8 Mbps on the difference could not be seen (a PSNR above 40 dB) in both formats and on both systems, so Automatic starts there. Its ceiling is about four times that, for a screen with four times the pixels, and more than that brought nothing visible. Data saver starts at its ceiling of 2 Mbps: with less, the Mac shows a few pictures per second. At that rate, 20 frames per second kept text in HEVC far sharper than 30.
- **A picture the Mac leaves out is not a failure.** The low-latency encoder skips pictures to stay within a low bitrate, and says so. The repeats bring what was skipped.
- **On Linux everything runs on one thread** that iterates the PipeWire loop and asks the pacer what to do between events. Mutter only sends frames when something changes, so the newest buffer is kept and encoded again when needed. Its own limiter drops frames that are slightly early, so frames are requested without a limit and paced in Eagle.
- **DMA-BUF is asked for in linear layout**, which every encoder can import. When the graphics card cannot import Mutter's buffers, captures use shared memory from then on.
- **The options of VideoToolbox are few, each with a reason.** Real time and no reordering, because each picture is shown as it comes, and the colors, which the video would otherwise describe wrongly. Apple also recommends giving the expected frame rate, but with 60 the encoder skipped 97 of 114 pictures at 2 Mbps, and 16 without it. The profile and the interval between key frames changed nothing: the low-latency mode already uses High for H.264 and made one key frame in 1,300 pictures.
- **FFmpeg is loaded when present** and never linked. Only the start of `AVFrame` is declared, which has not changed since FFmpeg 2. Threads are off because each one would add a frame of delay.
- **The bitrate controller forgets the shortest delay it has seen** from time to time: the path may change from a relay to a direct connection, or from Wi-Fi to cable.
- **The picture has a layer of its own on the Mac**, so a new frame does not redraw the interface.
- **The surface never waits for the monitor**, which would hold up the keyboard and mouse. The compositor of both systems already shows whole frames only.

## Hardware video on Linux

- **Eagle writes the headers of the video.** Drivers fill them in differently, or not at all, and the viewer needs the parameters next to each key frame. A driver that does not accept ready-made headers is not used.
- **The picture order in H.264 is type 2**, in which pictures are shown in the order they are decoded. The viewer then has nothing to wait for.
- **One reference picture and no periodic key frames.** The viewer asks for a key frame when it needs one.
- **The rate control may use a fifth of a second at once.** On an AMD RX 6600, changing windows at 4 Mbps left text unreadable for more than fifteen frames with a buffer of 100 ms or less, and readable at once from 120 ms on. The rest is a margin for other cards. It starts half full, which made text in HEVC clearer after such a change than a full one.
- **The encoder may not fill the bitrate with padding.** Without that option, a still screen in H.264 cost as much as a moving one on that card. The option against skipped pictures changed nothing and was left out.
- **HEVC can go over the bitrate on that card** when noise covers the whole screen at a low rate: 25 Mbps when asked for 6. Only a buffer of 50 ms prevented it, at the price above, and a film in a window stays within the rate. H.264 does not do it.
- **The buffer and the bitrate are sent together, and only when the bitrate changes.** The AMD driver ignores a new buffer that comes alone.
- **HEVC claims the High tier and at least level 5.1.** A key frame full of text is far larger than the Main tier and the lower levels allow. Viewers only use both to know whether they can cope.
- **The conversion to video says BT.709 on both sides.** Saying that the screen is sRGB, which is true, makes the card convert the brightness curve as well and shifts every gray. The header of the video says sRGB, so viewers show what the screen had.
- **The driver decides which tools HEVC uses.** Block sizes and features come from what it reports, because a header that promises something else makes a stream nobody can decode. One that reports nothing gets H.264.
- **Tested on AMD only.** A driver that reports it does not take pictures of type P gets type B ones with the same reference on both lists, and one that only has the low-power encoder gets that. Both exist for Intel's cards and have never been run.

## Input

- **Keys are Linux evdev codes**: positions on the keyboard, not characters.
- **Only the left modifiers are translated** between Command and Ctrl. The right-hand ones stay literal.
- **Input on GNOME opens together with the session, and starts with a key that means nothing** (code 240). GNOME creates its virtual keyboard on the first key it gets, and programs only see it a moment later, so the first key of every session used to be lost.
- **GNOME has no pinch to inject.** Zoom goes as Ctrl and scroll, which applications understand. A notch of the wheel is 10 units in Mutter and about 10% of zoom in most programs, so the scroll is as many notches as it takes to grow by what the fingers opened, and closing them by as much brings the page back to its size.
- **The numbers of the pinch on the Mac** are not in Apple's headers. They are the ones WebKit publishes in `CoreGraphicsTestSPI.h`.
- **Clicks in a row are counted by Eagle**, because macOS expects the number inside each event. The time between them is the one chosen in System Settings, and the distance allows for a finger on a phone.
- **Command+Q, H and W reach the remote computer** because the window is created without the default menu.
- **Input is sent to Mutter without waiting for an answer**, so it does not depend on a round trip.

## GNOME

- **Mutter's own interfaces instead of the portal.** They need no confirmation on screen, so the computer can be reached with nobody in front of it.
- **The screen is kept from locking during a session.** GNOME stops remote access while locked.
- **There is no virtual display on Linux.** Mutter only keeps one while it is being recorded, which does not fit one capture at a time.
- **The host's clipboard uses Mutter's remote desktop interface**, which works without a focused window. The first content it announces was already there, so it stays private.
- **Autostart and new windows use the installed path**, not the running one: after an update, Linux reports the old file as `eagle (deleted)`.
- **A theme's generic icon beats another theme's exact one.** Icons should match each other.
- **The tray asks for the color scheme from another thread.** It asks while drawing its menu, inside zbus's own runtime, where waiting for an answer from D-Bus ends the program.
- **The lines of the tray menu leave before their number changes**, and come back as new ones. To `ksni` all lines are the same item, so one that stays would have to move, and the tray extension that Ubuntu ships ignores moves.

## macOS

- **Permissions follow the signature.** With a developer certificate, macOS remembers who signed the app, and an update keeps them. Without one it remembers that exact build, so the next one has to ask again, and the entry left behind stays switched on without effect. Clearing Eagle's own entry makes macOS ask for the current one.
- **A new process checks the permissions.** macOS answers a running program from memory, so a permission given later goes unnoticed. When the new answer is better, the app reopens.
- **The virtual display uses private CoreGraphics classes**, found by asking macOS itself which methods they have. There is no public interface for it, so Eagle only offers it when all the classes are there.
- **The size of a virtual display is limited on the Mac that makes it**, because whoever connects chooses it and WindowServer does not check: on macOS 27, asking for 16384 × 8640 ended the session of the person using the Mac. The largest is 6016 × 3384, the resolution of Apple's Pro Display XDR, and the smallest is 1024 × 640 points, the smallest that macOS offers for the screen of a 13-inch MacBook Air.
- **A virtual display is Retina from a scale of √2 on.** macOS only draws at one or two pixels per point, and √2 is as many times larger than one as two is larger than it. It claims 110 points per inch, as desktop monitors have, and the same colors as the video, so nothing is converted on the way.
- **The virtual display always has the same identity**, so that macOS remembers where the person placed it. The numbers are Eagle's own: the first letters of its name, `VD` for virtual display, and its port as the serial number.
- **Eagle chooses the resolution itself right after creating a virtual display.** With the identity, macOS also remembers the last resolution, and prefers it to the one just asked for: after a display of 1920 × 1080, one of 3840 × 2160 came up as 1920 × 1080, and a Retina one came up without Retina.
- **`eagle serve` runs as an app without interface on the Mac.** A program that already asked about one display is only told about new ones if it runs as an app. Without that, CoreGraphics gave no resolution for the virtual display, and its video did not open.
- **What was on the clipboard before somebody connected stays private** to the host. The viewer does offer what is already on its own, since pasting it there is the point.
- **The toolbar leaves full screen through the window's delegate.** Set on the application instead, the option would outlive the window and could leave the Dock hidden.
- **Menu images ask to be visible.** macOS 27 hides them otherwise.
- **winit resets the cursor through the window's cursor rectangles**, so they are off while the remote cursor is shown.

## The other computer's files

- **Finder's bookkeeping files stay in memory** instead of littering the other computer.
- **Answers come at once when the other computer is off**, so the file manager never freezes. The NFS mount is soft, with short limits, for the same reason.
- **`mount` instead of `mount_nfs`.** `mount_nfs` cannot say what to call the server, and Finder would list it as `127.0.0.1`. The arguments follow `<nfs/nfs.h>`.
- **The Bonjour announcement uses port 9.** The disk is already open and Finder has nothing to ask there; it only looks for the device model, which chooses the logo.
- **NFS file handles start with a secret** that other programs on this computer cannot guess. Credentials in the calls are ignored.
- **WebDAV addresses use `<computer>.localhost`**, which is always this computer and a valid address. GNOME Files shows the real name.
- **WebDAV locks are accepted and not kept.** They only have to exist for the disk to be writable, and there is one person using it.
- **WebDAV answers nothing above the disk.** GNOME climbs as far as it gets answers and would mount that.
- **`gio open` instead of `xdg-open`.** `xdg-open` may take the address for a web page; `gio` sees a folder and opens the file manager.
- **Renaming a computer opens its disk again**, because the file manager would keep the old name.

## Interface

- **Gold always means "connected"**, and is Eagle's only color of its own.
- **Nothing moves by itself.** Numbers that change have a fixed space, and a changed delay does not rebuild a window.
- **The window is as tall as its content**, so nothing is hidden behind scrolling, and scrolls only when the screen is too short. Its height changes only together with the content, and never shrinks under someone who made it larger.
- **Glass over a picture is always dark**, which reads best. Elsewhere the person's own style applies.
- **egui blends in gamma space**, so its target is a plain format, not sRGB.
- **Images in the tray menu differ between the two Linux paths.** GNOME's AppIndicator menu has one line of text and one picture at the end, so the status follows the name there. Eagle's own extension has a column for it.

## Updates

- **Eagle says when there is a new version and never installs it by itself.** An update closes the sessions and, on a Mac without a signed copy, takes away the permissions, so the moment is the person's choice.
- **`SHA256SUMS` is all it asks for.** The names in it say the version and the lines say the checksums, so both always come from the same release. GitHub's API would tell the same, with a limit of 60 questions per hour for each address.
- **The package is the same one people download.** There is no second format to build, test and sign. On Linux, the script inside the `.tar.gz` installs it as it did the first time, so the icon and the extension are updated too.
- **The new program is opened once before replacing the old one.** `--version` fails if the system is too old for it or the signature is broken, while the old one is still in place.
- **On a Mac, the new version has to satisfy the signature of the old one.** The question is the one macOS itself asks before keeping a permission, so an accepted update never loses them. It comes before opening the new program. A copy without a certificate accepts any signature, which is how it becomes a signed one.
- **The certificate is far from the build.** One job compiles, with the code of every dependency running, and never sees a secret. Another one takes the finished app, signs it and sends it to Apple.
- **A release without the certificate fails.** An unsigned version would be refused by every signed copy, and would take the permissions from the others.
- **On a Mac, the two apps change places in one step** (`renamex_np` with `RENAME_SWAP`). There is no moment without an app, and a failure leaves the old one.
- **On Linux, the agent becomes the new program** (`exec`) instead of opening another. It keeps its process number, so systemd and whoever else started it notice nothing.
- **On a Mac, the app opens again only after the old process is gone.** Two agents do not run at once: a new one that found the old one still closing disks would give up. The shell that waits has a process group of its own, because launchd ends the whole group of an app opened at login.
- **The window shows up after an update on a Mac**, since that is where permissions that were lost are given again.
- **The menu leads to the window instead of updating.** A menu closes when clicked and has nowhere to show progress or a failure.
- **TLS comes inside the program, and the certificates from the system.** `curl` does not come with every Linux. `rustls` with `aws-lc-rs` is its authors' choice; `ring`, half the size, is marked as obsolete there.

## Releases

- **Merging the version publishes it.** There is no tag to push afterwards, and forget, or push on another commit. The tag appears together with the release, so a version without one was never published.
- **The changelog chooses the number.** Whoever writes the entry already says whether it is a fix or something new.
- **A person opens the pull request of a version**, with a link that the workflow leaves ready. One opened by GitHub Actions would need a permission for the whole repository, and its checks would wait for approval anyway.

## GNOME Shell extension

- **It wraps GIO's asynchronous calls itself** instead of using `Gio._promisify`, which changes objects shared with the Shell and every other extension. The Shell already does it to `read_line_async`, with another ending.
- **It keeps no state.** The agent describes the whole menu, and what was chosen goes back as it came.

## iPhone app

- **The phone finds the computers through Tailscale's own DNS.** iOS gives no way to ask the Tailscale app who is on the tailnet, but its resolver at `100.100.100.100` answers which name each address has, from the phone itself. The search asks about every address Tailscale can give, and the first computer running Eagle that turns up tells about the others.
- **Common names go first.** The whole range is four million addresses and takes seconds, or longer on a phone. Names like `macbook` and `ubuntu` are tried while it runs, and usually end the search at once.
- **The search stops at the first answer that did not come from Tailscale.** Its own answers are marked as authoritative. One without the mark was passed on to another DNS server, which should not be asked about a whole tailnet.
- **A computer leaves the list when Tailscale's DNS no longer knows its address.** One that is off still has a name there, so it stays. Being absent from another computer's answer is not enough, because each one only tells about those it has seen running Eagle. Without a name for the phone itself, the answer is not trusted and nobody is forgotten.
- **Names chosen on the phone stay on it**, as each computer already keeps its own.
- **The session page measures its own safe area.** It covers the others, and the pages underneath do not follow the rotation, so their margins would be the portrait ones.
- **SwiftUI draws the lists, menus and buttons.** Glass, swipe actions and context menus then come from the system instead of being imitated. The picture, the pointer and the keyboard stay in UIKit.
- **Typing goes by key only for letters, digits and a few controls**, which every layout has in the same place. Anything else is pasted, so the other computer's layout never changes what arrives. A paste waits 80 ms for the clipboard to land first.
- **Everything sent goes through one queue**, so the screen never waits for the network and keys keep their order.
- **A failed send closes the connection.** Part of a message may already have left, and what followed would be read as garbage.

## Apple Watch app

- **The watch talks only to the iPhone.** watchOS does not let an ordinary app open a TCP connection ([TN3135](https://developer.apple.com/documentation/technotes/tn3135-low-level-networking-on-watchos)), although its simulator does, and there is no Tailscale for it.
- **The watch always asks and the phone always answers.** A message from the watch wakes the phone's app in the background; the other way around it would not. Every request to control says to which computer, so the phone opens the session when there is none, and closes it after 10 seconds without hearing from the watch.
- **Two conversations, each with one message at a time.** One carries what the hand does, the other brings the screen, so a picture on its way never holds a click. What happens while the phone has not answered goes together in the next message, and of moves in a row only the last one goes, so a slow link makes the pointer jump instead of lag.
- **The phone opens the video and sends the watch still pictures.** watchOS has no VideoToolbox, so the watch cannot open the video itself. The phone cuts the part of the screen the watch shows, shrinks it to the watch's pixels and sends a JPEG. HEIC was about a third smaller, but took two to three times as long to make in the background.
- **For the watch, the phone decodes in software.** The phone's app is in the background when the watch is in use, and iOS can take the hardware decoder away there. On an iPhone 16 in the background, a frame of 2560 × 1664 took 10 ms to decode and up to 8 ms to cut, compare and compress. Shrinking the planes of the video before converting the colors is what makes the second part cheap: converting the whole frame first took from 60 to 160 ms.
- **The next picture only leaves when the watch asks, and only if it looks different.** The link sets the pace by itself. Computers keep sending frames that differ only in compression noise, so the phone compares each cut with the last one it sent, and while they look the same it holds the question for up to a second. A picture stays under 60 KB, losing quality if needed, because WatchConnectivity refuses messages that are too large.
- **The watch places each picture where it belongs on the screen**, over the last one of the whole screen. The pointer and the zoom answer at once, before the phone has sent the sharper part.
- **On the watch the finger moves the pointer instead of touching the screen.** A button is a few millimeters wide there and the finger covers it. The crown zooms, as in Photos and Maps, and a button changes it to scrolling.
- **A click sends the position first**, on the phone and on the watch. Both draw the pointer themselves, so the click has to land where it shows.
- **One gesture tells a tap from a drag on the watch.** With a separate tap gesture, watchOS takes short drags as taps, and fine moves of the pointer became clicks.
- **What each gesture sends is decided in the shared core**, not in the watch's views, so it is tested on a Mac without a watch or a simulator.
- **The phone keeps its own copy of the list of computers**, because JavaScript does not run when the watch wakes the app.

## Sound

- **Opus gets 160 kbps.** Its specification, RFC 6716, finds 64 to 128 kbps right for stereo music in packets of 20 ms. Eagle's have 10 ms and no look-ahead, which are quicker and cost quality, so they get more.
- **A packet has at most 1,276 bytes**, the largest frame of that specification and the byte that describes it.

## Dependencies

- **`postcard` without its default features**, which bring an old `heapless` with known soundness problems.
- **`unsafe-libopus`** is Opus translated to Rust, so no system library is needed.
- **`wgpu` stays at the version that `egui-wgpu` uses**, since each hands the other its types. Dependabot does not offer its major versions, which can only come together with one of `egui`.
- **`@expo/ui`** gives JavaScript the SwiftUI components, so the iPhone app has the system's own look without a second set of Swift pages.
- **`@bacons/apple-targets`** puts the watch app in the Xcode project that Expo generates, which Expo does not do by itself.
- **`libva` is loaded when present** and never linked, so Eagle runs without it and encodes on the processor.
- **`cargo deny` only lets in permissive licenses**, listed in `deny.toml`, and `scripts/npm_licenses.py` does the same for the iPhone app. There, MPL-2.0 and CC-BY-4.0 are accepted in tools that build the app and do not go inside it.
