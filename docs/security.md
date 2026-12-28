# Security model

Remote control is full control. This page says what Eagle exposes, whom it lets in, and what it does not protect against.

## What is reachable

| Address | When | Who can reach it |
| --- | --- | --- |
| This computer's Tailscale addresses, TCP 47110 | While **Allow connections** is on | Devices in your tailnet, subject to the check below |
| `127.0.0.1`, random TCP port | From the first time you open another computer's files until Eagle quits | Programs on this computer, subject to the check below |
| `agente.sock`, in Eagle's private folder | While Eagle is open | Your own user on this computer, including GNOME Shell when Eagle's extension draws the menu |

Eagle never listens on the local network or on all interfaces. It does not use Tailscale Funnel or Serve. If Tailscale disconnects, the listeners close.

## Who gets in

For each connection, Eagle asks the Tailscale daemon on this computer who owns the source address. Tailscale guarantees that a tailnet address belongs to the device using it. The connection goes ahead only if all of this is true:

1. The address is in the ranges Tailscale hands out (`100.64.0.0/10` or `fd7a:115c:a1e0::/48`).
2. It belongs to a known device, and not to this same computer.
3. The device is not blocked in **Who can connect**.
4. The device has no tags, since a tagged device has no owner to vouch for it.
5. It belongs to the same Tailscale user as this computer, or to a login in `allow_users`.

Anything else is closed without an answer. If the settings file cannot be read, nobody gets in, because the list of blocked devices is unknown. Open sessions and file connections are checked again while they last, so blocking a device also cuts off what it has open. A file already being transferred may finish.

The protocol starts with bytes that are valid in neither HTTP nor TLS, so a web page cannot make a browser speak it.

## What a connected device can do

- See the screen, hear the sound, and use the mouse and keyboard
- Read and change files in the home folder through the file manager. Eagle refuses to delete or replace the home folder itself
- Copy any file that your user can read, since that is how files copied to the clipboard are brought over
- Exchange the clipboard during a session
- Send files to the Downloads folder
- See which of your computers run Eagle, with their names, systems and Tailscale addresses (the iPhone app uses this to list them)

An Apple Watch paired with an allowed iPhone controls the computers through it, and appears in Eagle as that iPhone. Blocking the iPhone blocks the watch.

Since keyboard access is enough to do anything you can do, treat each allowed device as you would treat someone sitting at the desk.

## Files on this computer

To show another computer in the file manager, Eagle runs a small file server on `127.0.0.1` and passes the operations on.

**On a Mac (NFS).** The address to mount includes a random key, made for each disk, and file handles carry another one. Other programs cannot guess them.

**On Linux (WebDAV).** The server looks up which user owns each incoming connection and answers only yours. Requests from web pages are refused by their `Host` and `Origin` headers.

Programs running as your own user can reach the disk while it is mounted, as with any disk.

While a disk is open on a Mac, Eagle also announces that computer's name through Bonjour so that Finder shows the logo of its system. The announcement uses Bonjour's local-only interface and is not sent to the network, although macOS asks for local network access before allowing it.

## Clipboard

- What you copy on the computer in front of you is sent only while the session window is in use.
- What is copied on the computer being controlled is offered to everyone connected to it, for as long as the session lasts.
- Entries marked as secret by password managers are skipped, as long as the manager follows the usual conventions (`org.nspasteboard.ConcealedType` on a Mac, `x-kde-passwordManagerHint` on Linux).

## Encryption and privacy

Tailscale's WireGuard encrypts everything from one computer to the other, including when the connection goes through one of its relays. Eagle adds no encryption of its own.

Between an Apple Watch and its iPhone, the pictures of the screen and what you type travel over the link that Apple keeps, and encrypts, between the two. Eagle stores them on neither.

To find the computers, the iPhone app asks Tailscale's resolver, inside the phone, which names the tailnet's addresses have. It stops if an answer shows that the questions are being passed on to another DNS server.

There is no Eagle server, account, telemetry or crash report.

## Updates

Eagle never installs anything by itself. What it does:

- **Once a day it asks GitHub** for the list of files of the newest release, over HTTPS and with nothing that identifies you or this computer. As with any site you visit, GitHub sees your IP address. Turn off **Tell me about new versions** and it only asks when you press **Check**.
- **When you press Update**, it downloads the package of that release and compares it with the SHA-256 in the list. Anything different is thrown away. Then it opens the new version once, to see that it works on this computer, before putting it in place of the old one.
- **On Ubuntu with the `.deb`**, the system asks for your password, because the package is installed for everyone. Eagle never sees it.

- **On a Mac**, a copy signed with a developer certificate only accepts a version with the same signature, and does not even open one without it.

The list and the package come from the same place, so the checksum protects against a broken download or a connection somebody tampered with, and not against somebody who swaps both. On a Mac, the signature stops that swap too. Neither stops somebody who takes over the project's GitHub account, because releases are signed there: only the job that signs reaches the certificate, and it builds nothing, but whoever controls the account can start it. On Linux it is the same trust as downloading from the releases page. To check which commit and workflow made a file, use [GitHub's signed statement](user-guide.md#checking-a-download).

## What this does not cover

- **Your Tailscale account.** Whoever takes it over can add a device and reach your computers. Use two-factor authentication and device approval.
- **A compromised device of yours.** It is let in like any other. Remove it in the Tailscale admin console or block it in Eagle.
- **Tailscale access rules.** If your policy blocks TCP 47110 between two devices, Eagle does not work between them. You can also use those rules to restrict it further.

## Reporting a problem

Please do not open a public issue for a vulnerability. Use **Report a vulnerability** in the repository's Security tab if it is available, or contact the maintainer privately.
