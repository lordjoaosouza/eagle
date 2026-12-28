# Development

## Build

```bash
cargo build --profile quick    # close to release speed, much faster to build
```

The `release` profile is what the install scripts use, with full link-time optimization. To package a quick build:

```bash
PROFILE=quick ./packaging/mac.sh --install
```

On Linux, building the PipeWire bindings needs `libclang`. If you have the library without the `clang` package, its headers are missing; `packaging/linux.sh` shows how to point to GCC's.

## Checks

```bash
scripts/check.sh               # everything this system can check
scripts/check.sh lint test     # only some of it
```

`scripts/check.sh --help` lists the checks and the tools they need. Run them on both systems: part of the code exists only on one of them.

| Check | What it looks at |
| --- | --- |
| `version` | One version across the files, its entry in the changelog, and the same protocol in Rust and in Swift |
| `format`, `lint`, `test` | rustfmt, Clippy without warnings with and without the optional features, and the Rust tests |
| `oldest-rust` | Builds with the `rust-version` of `Cargo.toml` |
| `dependencies` | Licenses, known flaws and origin of the Rust crates (`cargo deny`) and of the npm packages |
| `mobile` | Types, ESLint and Prettier |
| `swift` | `swift format` and the tests of the Swift core. Only on a Mac |
| `scripts` | ShellCheck, `shfmt`, and the syntax of the GNOME extension |
| `workflows` | actionlint and zizmor |
| `prose` | Typos in the documentation |

[CI](../.github/workflows/ci.yml) calls the same script, on Ubuntu and macOS, for each push to `main` and each pull request, and once a week for flaws found since. Its last job, *Quality gate*, passes only when all the others did, so it is the one to require before merging. [CodeQL](../.github/workflows/codeql.yml) looks for security problems in the Rust, TypeScript, Python and workflow code. GitHub only offers it for free in public repositories, so it skips itself in a private one. Swift is left out, because it would need to build the whole app.

The tests of the video encoder need a graphics card, so they only run when asked, on a Linux computer:

```bash
cargo test vaapi -- --include-ignored
```

The lints chosen on top of Clippy's defaults are in `[lints.clippy]`, in `Cargo.toml`. A lint is silenced with `#[expect(…)]`, which complains once it is no longer needed.

| Tests | Where |
| --- | --- |
| Rules: access, names, pacing, bitrate, keys, settings | Next to the code, in `mod tests` |
| The exact bytes of the protocol | `src/proto/contract.rs`, and `ContractTests.swift` for the iPhone app |
| The tailnet search, what each gesture sends and what the watch gets | `mobile/modules/eagle/ios/Tests` |
| The JSON that windows and the GNOME extension exchange with the agent | `src/agent/model.rs`, `src/agent/menu.rs` |
| The file servers, over real sockets with a fake computer behind them | `src/disk/nfs/server/tests.rs`, `src/disk/dav/` |

## Try a whole session

`eagle script` is a viewer without a window. It reads one command per line and prints what comes back, for trying a session from another program. It is only built with its feature:

```bash
cargo run --profile quick --features script -- script ubuntu-desk <<'END'
move 0.5 0.5
button 0
keys 29 46
wait 500
clipboard
picture 0 0 1280 800 /tmp/screen.png
END
```

The commands are in [`src/cli/script.rs`](../src/cli/script.rs).

## Run beside the installed copy

Eagle allows one copy per settings folder. Use another folder to run a second one:

| Variable | Effect |
| --- | --- |
| `EAGLE_HOME` | Another folder for settings and the control socket |
| `EAGLE_DOWNLOADS` | Another folder for received files |
| `EAGLE_LANG` | `en` or `pt`, instead of the system's language |
| `EAGLE_ALLOW_SELF` | Accepts connections from this same computer. For tests only |
| `EAGLE_PASTEBOARD` | On a Mac, another clipboard instead of the real one |
| `EAGLE_RELEASES` | Another address to look for updates, instead of the project's releases on GitHub |

```bash
EAGLE_HOME=/tmp/eagle-dev cargo run --profile quick -- window
```

The port is fixed, so only one copy can share the computer at a time. The other one still works as a viewer.

To try input on Linux without touching your own session, use an isolated GNOME:

```bash
dbus-run-session -- gnome-shell --headless --no-x11 --virtual-monitor 1280x800
```

Give it its own `HOME`, `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME` and `XDG_DATA_HOME`, and start `pipewire` and `wireplumber` inside, so that nothing reaches your settings or your speakers. With `EAGLE_ALLOW_SELF=1`, `eagle serve` and `eagle script` can both run there.

## Try an update

Only a copy that came from a package updates itself, so `cargo run` says that it comes from the source. To try one without publishing anything, make the packages of a higher version, put them where GitHub would have them, and point an installed copy there:

```
site/latest/download/SHA256SUMS
site/download/v9.9.9/Eagle-9.9.9-macos-arm64.dmg
```

```bash
python3 -m http.server --directory site 8000
```

```bash
EAGLE_RELEASES=http://127.0.0.1:8000 EAGLE_HOME=/tmp/eagle-dev /tmp/Eagle.app/Contents/MacOS/eagle
```

`eagle update` with the same variables then goes through all of it. On a Mac, a copy signed with a certificate only accepts another one signed with it; `SIGN_IDENTITY` in `packaging/mac.sh` signs both. On Linux, the copy has to be at `~/.local/bin/eagle` or `/usr/bin/eagle`; give it another `HOME`, or a container.

## GNOME Shell extension

The top bar menu on GNOME is in [`packaging/gnome`](../packaging/gnome/extension.js). It only draws what the agent describes, so the menu itself, its texts and its order stay in [`src/agent/menu.rs`](../src/agent/menu.rs) for every system.

On Wayland, GNOME Shell reads an extension's code once per login: after changing `extension.js`, log out and back in, or try it in the isolated GNOME above with `XDG_DATA_HOME` and `XDG_CONFIG_HOME` pointing to temporary folders, so it does not touch your own settings. Its messages go to the journal:

```bash
journalctl --user -b -o cat _COMM=gnome-shell | grep -i eagle
```

## Packages

`./packaging/mac.sh --package` and `./packaging/linux.sh --package` make the files of a release in `dist/`, with the licenses of the libraries inside, which [`scripts/notices.sh`](../scripts/notices.sh) collects with `cargo about` (`cargo install cargo-about --features cli`). [Releasing](releasing.md) tells how a version comes out.

## Conventions

**Commits** follow [Conventional Commits](https://www.conventionalcommits.org): `feat(host): …`, `fix(ui): …`, `docs: …`.

**Text shown to people** is written in both languages, side by side, where it is used:

```rust
t!("Conectar", "Connect")                                 // fixed text
tf!("Você está em {}", "You are on {}", name)             // with values
msg!("O disco está cheio", "The disk is full")            // sent to the other computer
```

**Comments.** The code has none that explain it: when something needs one, a better name or a smaller function usually does the job. A reason that code cannot express goes to [Decisions](decisions.md). Only what tools or licenses require stays in the source.

**Errors** that a person will read are a `Msg`, in both languages, and are returned until something can show them: the interface, the other computer or the command line. What nobody can act on goes to `log::report(context, detail)`, the only place that writes to the log.

**Settings** change only through `config::update`, which locks the file: windows and the agent are separate processes.

**Protocol changes** that older versions cannot read need a new `VERSION` in `src/proto/wire.rs` and in `Protocol.swift`, and a new [minor version](releasing.md#what-the-numbers-mean). New messages go at the end of their enum, and their bytes go into both contract tests.

**Platform code** stays in `src/platform/<system>` behind the same names, so the rest of the program does not need to know where it runs.

**Limits and times** are constants with a name and, where possible, a type that carries the unit (`Duration`).

## System logos

The logos in `assets/os` come from [Simple Icons](https://simpleicons.org). From them:

- `swift packaging/icons.swift` draws the white pictures of the app and the icons Finder shows in its lists.
- `python3 packaging/symbols.py` makes the symbols of Finder's sidebar and declares them in `Info.plist`. Finder only accepts them compiled, and the compiler comes with Xcode: push, let the *Symbols* workflow build them, and download the result with `gh run download -n Assets -D packaging`.

Finder remembers what it found in an app until it is restarted, so a new symbol may take a `killall Finder` to show up.

## Documentation images

The images in the documentation are drawn in [`docs/mockups/mockups.html`](mockups/mockups.html), with the app's own English texts and made-up computers. When the interface or its texts change, edit that file and render them again on a Mac:

```bash
swift docs/mockups/render.swift
```

They all show the same moment, so that one image never contradicts another:

- studio-mac (macOS) has been connected to ubuntu-desk (Ubuntu) for 12 minutes. travel-air (macOS) is available. render-box (Fedora) is off and can be woken.
- `mac-disconnected` is render-box going off a moment earlier, and `mac-options` is the same session with its menu open. `ubuntu` and `ubuntu-menu` show ubuntu-desk's second workspace; the editor and terminal that studio-mac sees are on the first.
- The Macs are dark with a blue accent. ubuntu-desk is dark with a purple accent and the Tela-circle purple icons, and Eagle follows that accent.
