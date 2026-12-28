# Changelog

What changes for the people who use Eagle, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versions follow [Semantic Versioning](https://semver.org). [Releasing](docs/releasing.md) says what each number means here.

Each version names its protocol. Computers and phones only talk to others with the same one.

## [Unreleased]

## [0.3.0] - 2026-12-28

Protocol 4.

### Changed

- The window opens with the size of what it shows, on the Mac and on Linux, and follows it when something appears or goes away. That is also the smallest it can be. A window made larger by hand stays that way.

### Fixed

- On the iPhone and the Apple Watch, computers that left the tailnet no longer stay in the list.
- On a Mac, the text shown while there is no other computer is no longer cut.
- On Linux, the name is centered in its field while renaming a computer.

## [0.2.0] - 2026-12-28

Protocol 4.

### Added

- Updates from Eagle itself: it says when there is a new version, and downloads, checks and installs it when asked. Also as `eagle update`. Whoever has 0.1.0 still needs to install this version by hand.

### Changed

- The Mac app is signed with an Apple developer certificate and checked by Apple. macOS opens it without a warning and keeps its permissions after an update. Coming from 0.1.0, they have to be allowed once more.
- On a Mac, `eagle window` shows the window also when Eagle was closed.

## [0.1.0] - 2026-12-28

First release. Protocol 4.

### Added

- Remote screen between Macs and Linux computers with GNOME, with hardware video in HEVC or H.264 and a quality that follows the network.
- Mouse, scrolling and keyboard, with Command and Ctrl translated between systems.
- Every display of the other computer, and a virtual one the size of the window when it is a Mac.
- Copy and paste of text, HTML, images and files, in both directions.
- The other computer's files in Finder and in GNOME Files.
- Sound from the other computer.
- Waking computers that sleep on the same local network.
- Menu in the Mac's menu bar and in GNOME's top bar, with every computer and who is connected.
- Command line for all of it.
- Packages ready to install, with their checksums: `.dmg` for the Mac, `.deb` for Ubuntu and `.tar.gz` for other Linux systems.
- iPhone app with screen, touch, keyboard, sound and files, and an Apple Watch app that goes through it.
- Interface in English and Portuguese.

[Unreleased]: https://github.com/lordjoaosouza/eagle/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/lordjoaosouza/eagle/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/lordjoaosouza/eagle/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/lordjoaosouza/eagle/releases/tag/v0.1.0
