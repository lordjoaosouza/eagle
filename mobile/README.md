# Eagle for iPhone

The phone side of Eagle, made with Expo. It does what the desktop viewer does, over the same protocol and only inside your tailnet.

![The list of computers and a session with an Ubuntu computer](../docs/images/iphone.jpg)

What it does:

- **Computers**: looks on your tailnet for the computers running Eagle, and lists each one by the logo of its system and its name on the tailnet. Touch and hold to give it another name on this phone; an empty one brings the tailnet's back. Only when nothing is found does it ask for an address (`macbook`, or `100.x.y.z`).
- **Screen**: the picture (HEVC or H.264, decoded in hardware), the sound, and control:
  - one finger moves the pointer like a trackpad, or clicks where you tap in touch mode;
  - tap clicks, two-finger tap right-clicks, touch and hold drags;
  - two fingers scroll, pinch zooms the picture here.
- **Keyboard**: letters and digits go by key; anything else (accents, symbols) is pasted, so the other computer's layout never changes what arrives. A hardware keyboard sends every key by position. A bar adds Esc, Tab, arrows and the rest; a menu has the common shortcuts.
- **Files**: browse the home folder, share or save a file, send files, make folders, rename and delete.
- **Clipboard**: what is copied there can be pasted here; a button sends what you copied here.

## Apple Watch

The iPhone app brings one for the watch, which shows the screen of the computer and controls it.

![The list of computers, the whole screen of an Ubuntu computer and a part of it up close](../docs/images/watch.jpg)

- It lists the same computers.
- Dragging moves the pointer, and a tap clicks where the pointer is. A button does the right click.
- The Digital Crown zooms in around the pointer, and the picture follows it. The button at the top changes the crown to scrolling.
- Another one takes dictation or handwriting and types it there.
- The keys page has the arrows, Enter, Esc, space and a few shortcuts.

There is no sound, and the picture is a series of stills, as many per second as the link between the watch and the phone allows. The watch talks to the iPhone, and the iPhone to the computer, so the phone has to be near, with Tailscale on. The Eagle app does not need to be open.

## How it is built

| Part | Where |
| --- | --- |
| Protocol, connection, video, sound, files and typing rules | `modules/eagle/ios/Core` (Swift, no iOS-only code) |
| Screen view, gestures, keyboard | `modules/eagle/ios/Screen` |
| What answers the watch | `modules/eagle/ios/Watch`, `RemoteControl.swift`, `RemotePictures.swift`, `ScreenCutout.swift` and `VideoPlanes.swift` in `modules/eagle/ios/Core` |
| What the phone and the watch share: their messages, the zoom, what each gesture sends | `modules/eagle/ios/Core/Shared` |
| The watch app (SwiftUI) | `targets/watch` |
| The open session and the downloads, shared with JavaScript | `modules/eagle/ios/ScreenSession.swift`, `Files.swift` |
| What JavaScript calls | `modules/eagle/ios/EagleModule.swift`, `modules/eagle/src` |
| How the phone finds the computers | `modules/eagle/ios/Core/ComputerSearch.swift`, `TailnetNames.swift` |
| Pages, one file each | `src/app` (Expo Router) |
| Components and hooks of each page | `src/computers`, `src/files`, `src/session` |
| Texts, saved settings, dialogs and system logos | `src/lib` |

The lists, menus and buttons are SwiftUI, through [`@expo/ui`](https://docs.expo.dev/versions/latest/sdk/ui/), so they look and behave like the rest of iOS. Liquid Glass needs iOS 26 or watchOS 26; older versions get the usual materials and buttons.

The Swift core is plain Foundation, VideoToolbox and AVFoundation, so `Package.swift` builds and tests it on a Mac without Xcode. The tests pin the same bytes as `src/proto/contract.rs`. The app itself is built from `EagleKit.podspec`, which leaves the package, its tests and `Check` out.

The watch app is added to the Xcode project by [`@bacons/apple-targets`](https://github.com/EvanBacon/expo-apple-targets), from `targets/watch/expo-target.config.js`. The files in `targets/watch/Shared` are links to `Core/Shared`, one by one, because Xcode does not follow a link to a folder: a new file there needs its link here.

`eagle-check` tries the core against a real computer: it lists the computers, copies a file there and back inside a temporary folder, and watches the screen for five seconds without touching anything:

```bash
cd mobile/modules/eagle/ios
swift run eagle-check ubuntu-desk
```

## Building

Everything is built on your Mac; nothing goes through Expo's servers.

You need Xcode (App Store) and CocoaPods (`brew install cocoapods`). Then:

```bash
cd mobile
npm install
npx expo run:ios                 # simulator
npx expo run:ios --device        # your iPhone, connected by cable
```

`ios/` is only generated when it is missing. After changing `app.json`, the packages or `targets/`, generate it again with `npx expo prebuild -p ios --clean`.

The two apps cannot talk to each other in the simulators of version 27.3: the phone never finishes activating the connection to the watch. Try the watch app on real devices.

The watch app is installed with the one for the iPhone. If it does not appear, install it from the Watch app on the phone.

Before the first install on a device:

1. In Xcode, open *Settings → Accounts*, add your Apple account, then *Manage Certificates → + → Apple Development*. Without it, Expo stops with "No code signing certificates are available to use". If the certificate is there and the message stays, the Mac lacks Apple's current intermediate: open *Worldwide Developer Relations - G3* from [Apple PKI](https://www.apple.com/certificateauthority/) and add it to the login keychain, leaving its trust settings alone. `security find-identity -v -p codesigning` must list the certificate.
2. Connect the iPhone, unlock it and tap *Trust*. Then turn on *Settings → Privacy & Security → Developer Mode* and restart it. The watch has the same switch, and joins Xcode in *Xcode → Open Developer Tool → Device Hub*, with *+ → Pair Nearby Device*.

Expo takes the team from the certificate and sets it for both apps, so the warning about `ios.appleTeamId` can be ignored. Expo only asks Apple for the signing profiles while the generated project has no team: if a first install fails and the next one says there are no profiles, generate `ios/` again.

With a free Apple account the app runs for 7 days, then has to be installed again.

The phone needs the Tailscale app connected to the same tailnet.

Checks:

```bash
npm run check     # types
npm run lint      # ESLint and Prettier
npm test          # Swift core, on a Mac
npm run format    # Prettier and swift format
```
