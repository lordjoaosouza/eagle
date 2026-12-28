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

1. Run `scripts/check.sh` on a Mac and on Linux. Try a session in each direction, since the tests do not open one.
2. Start [New version](../.github/workflows/new-version.yml), on the *Actions* page or here:

   ```bash
   gh workflow run new-version.yml
   ```

   It takes what is under *Unreleased* in [`CHANGELOG.md`](../CHANGELOG.md), chooses the number by the table above, writes it everywhere and sends the result to a branch. Only fixes make a patch, and anything else under *Unreleased* makes a minor. To choose the number yourself, add `--field version=1.0.0`.
3. Open the pull request with the link in the summary of that run, and read the changelog entry, which becomes the notes of the release.
4. Merge it once the *Quality gate* passes. **The merge is what publishes.**

The [Release](../.github/workflows/release.yml) workflow takes over when `main` gets a version without a tag. It runs every check again, builds the packages, installs and runs each one, signs the Mac's, and uploads them to a draft with the changelog entry as the notes. Then it downloads them back, compares them with `SHA256SUMS`, and only opens the release to everyone if they match. The tag is made at that moment, on the commit that was built.

`scripts/version.py release` does the same as *New version* on this computer, without sending anything.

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

The iPhone and Apple Watch apps are not part of the release: they are installed [from the source](../mobile/README.md#building).

## Signing the Mac app

The app is signed with a *Developer ID Application* certificate and checked by Apple (*notarized*), so macOS opens it without a warning and keeps its permissions after an update. The certificate shows the name of its owner to anyone who looks at the app.

The *Sign the package of the Mac* job needs these secrets in the `release` environment of the repository. Without them the release stops before publishing anything.

| Secret | What it is |
| --- | --- |
| `MAC_CERTIFICATE` | The certificate with its private key, exported from Keychain Access as `.p12`, in Base64 |
| `MAC_CERTIFICATE_PASSWORD` | The password chosen while exporting it |
| `NOTARY_KEY` | The contents of the `.p8` of an App Store Connect API key |
| `NOTARY_KEY_ID` | The identifier of that key |
| `NOTARY_ISSUER` | The *Issuer ID* shown above the list of keys |

1. Create the certificate in [Certificates](https://developer.apple.com/account/resources/certificates/list), which only the *Account Holder* can do. The request that it asks for comes from Keychain Access, under *Certificate Assistant*, and the private key stays in that Mac.
2. In Keychain Access, under *My Certificates*, export it as `.p12`.
3. In App Store Connect, under *Users and Access → Integrations*, create a team key with the *Developer* role. Its file can only be downloaded once.
4. Save the secrets. The commands that name no file ask for the value:

   ```bash
   base64 -i certificate.p12 | gh secret set MAC_CERTIFICATE --env release
   ```

   ```bash
   gh secret set MAC_CERTIFICATE_PASSWORD --env release
   ```

   ```bash
   gh secret set NOTARY_KEY --env release < AuthKey.p8
   ```

   ```bash
   gh secret set NOTARY_KEY_ID --env release
   ```

   ```bash
   gh secret set NOTARY_ISSUER --env release
   ```

5. Keep the `.p12`, its password and the `.p8` in a password manager, and delete the files.

In the settings of the environment, allow only the `main` branch, so that no other one reaches the secrets.

To see that the certificate and the key work without publishing, start the workflow by hand. It builds, signs and has Apple check the package, and stops there:

```bash
gh workflow run release.yml --ref main
```

**Always sign with the same team.** Installed copies refuse a version signed by another one, and only a new installation by hand gets them out of it. A renewed certificate of the same team is accepted. If the private key leaks, revoke the certificate with Apple.

## When something goes wrong

A failed release publishes nothing: the draft only becomes public with all the files in it, and there is no tag until then. Delete the draft if there is one. If the problem was outside the code, such as a password, run the failed workflow again. If it was in the code, fix it in `main` and start the release from there with a new version. Once published, a version is never replaced; the fix goes out as the next one.
