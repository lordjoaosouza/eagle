# Releasing

## What the numbers mean

Eagle follows [Semantic Versioning](https://semver.org). The computers, the iPhone app and the Apple Watch app share one number, written in `Cargo.toml` and copied elsewhere by `scripts/version.py`.

The **protocol** has a number of its own, `VERSION` in [`src/proto/wire.rs`](../src/proto/wire.rs), which goes up by one whenever older copies could not understand the new ones. Two copies of Eagle only talk to each other when it is the same in both.

| Change | Before 1.0 | From 1.0 on |
| --- | --- | --- |
| New protocol: every computer and phone has to update | Minor, 0.**2**.0 | Major, **2**.0.0 |
| Something new, same protocol | Minor, 0.**2**.0 | Minor, 1.**1**.0 |
| Fixes only | Patch, 0.1.**1** | Patch, 1.0.**1** |

So copies that differ only in the last number always work together. The changelog says the protocol of every version, and `scripts/check.sh version` fails if it does not.

## Steps

1. Write the new number everywhere:

   ```bash
   scripts/version.py set 0.2.0
   ```

2. In [`CHANGELOG.md`](../CHANGELOG.md), move what is under *Unreleased* to an entry with the version and the date, say its protocol, and update the links at the end.
3. Run `scripts/check.sh` on a Mac and on Linux. Try a session in each direction, since the tests do not open one.
4. Commit as `chore: release 0.2.0`, get it into `main`, and wait for the *Quality gate*.
5. Tag that commit and push the tag:

   ```bash
   git tag --annotate v0.2.0 --message "Eagle 0.2.0"
   ```

   ```bash
   git push origin v0.2.0
   ```

The [Release](../.github/workflows/release.yml) workflow takes over: it runs every check again, stops if the tag and the files disagree, builds the packages, installs and runs each one, and uploads them to a draft with the changelog entry as the notes. Then it downloads them back, compares them with `SHA256SUMS`, and only opens the release to everyone if they match.

## What comes out

| File | For |
| --- | --- |
| `Eagle-<version>-macos-arm64.dmg` | Macs with Apple silicon |
| `eagle_<version>_amd64.deb` | 64-bit PCs with Ubuntu 24.04 or newer |
| `eagle-<version>-linux-x86_64.tar.gz` | Other 64-bit PCs with a glibc at least that new, or without root |
| `SHA256SUMS` | Telling installed copies about the version, and [checking that a download is whole](user-guide.md#checking-a-download) |

**Installed copies read these names.** Eagle finds the newest version in the `SHA256SUMS` of the latest release: the name of a package says its version, and the line its checksum. A file with another name, or a release without this list, would leave the copies out there without updates. The names they look for are in `src/platform/mac/update.rs` and `src/platform/linux/update.rs`. A release marked as a pre-release is not offered to anyone.

In a public repository, each file also gets a statement signed by GitHub that says which commit and workflow made it:

```bash
gh attestation verify Eagle-0.2.0-macos-arm64.dmg --repo lordjoaosouza/eagle
```

The app for the Mac is signed without an Apple developer certificate, so macOS asks for confirmation the first time and for the permissions after each update. The iPhone and Apple Watch apps are not part of the release: they are installed [from the source](../mobile/README.md#building).

## When something goes wrong

A failed release publishes nothing: the draft only becomes public with all the files in it. Fix the problem, delete the tag and the draft if there is one, and tag again. Once published, a version is never replaced; the fix goes out as the next one.
