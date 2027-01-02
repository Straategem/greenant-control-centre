# Security

## How GreenAnt limits risk

- The app runs as a normal user, never asks for admin rights and installs no driver.
- Opens no ports. Only the updater goes online, and only once you allow it.
- Built-in lights are changed for the session only. Nothing is saved to the light controller's memory.
- Loads its system libraries only from the Windows system folder.
- Changes only its own power plan, and records your settings before switching so it can put them back.
- The app is written in Rust with open source parts for its window and tray icon. Every change is checked to confirm that only the updater uses a networking library, and the parts are checked against the public list of known security problems. On Linux, three small parts used for screen readers are no longer maintained; they have no known security holes.
- GitHub builds the downloads from the public code, with a signed record of where each file came from.
- Never opens a file on another computer when it lists your startup programs.
- Restoring a backup can't turn on battery history, or agree to full control or an AI agent for you.
- The optimiser changes nothing until you agree to full control. It saves your settings first, and stops if it can't.

## Updates

- The updater is one small part, in `rust/update`. It can only fetch, only over HTTPS, and only from `greenant.app` and this repository's releases on GitHub. It follows a redirect only to GitHub's own file servers. `check-privacy.ps1` checks that on every change.
- The list of versions is signed (Ed25519), and the public key is built into the app. The signature covers the version, size and SHA-256 fingerprint of each download. A list or file that doesn't match is thrown away.
- The private key isn't on GitHub, on the website or in the code. Releases are signed on the maintainer's own computer after checking GitHub's record that each file was built from the exact commit on that computer. So taking over the GitHub or website account isn't enough to send out a fake update.
- The list can't choose where a download comes from, run anything, or move you to an older version. GreenAnt remembers the newest version it has seen, so an old list can't be replayed to it later.
- Files are checked when they arrive and again just before installing. The new version must then run and report the right version number before anything is replaced.
- The version you already had does the swap and watches the new one. If the new one doesn't start properly within a minute, it puts the old version and your settings back. A power cut in the instant between the two steps of the swap could leave GreenAnt missing on Windows or a Mac. The earlier version would then be in the `.greenant-update` folder beside it.
- Nothing is installed until you choose it, security updates included.
- What it can't do: an attacker who controls the website could hide a new update from you, though not fake one. Someone who already controls your account on the computer could replace GreenAnt directly.
- The optional fan service isn't updated this way, because replacing it needs admin approval. Run its installer again for a newer one.

## The AI agent connection

- It's off until you agree to full control and then turn it on. Withdrawing either one stops it at once.
- Your AI app starts GreenAnt with `--agent` and talks to it directly. There is no open port and no network connection, and it can't use the updater.
- It has eight fixed requests and no way to run commands, open files or install anything. Every request is checked against the rules published for it, unknown options are refused, watt limits can't go above the laptop's own, and only GreenAnt's ready-made fan curves can be chosen.
- What it did is listed on the Optimise page, and one click puts everything back.
- Any program you run as yourself could make the same requests while the connection is on, just as it could already edit your settings file. The same limits apply to it.

## The optional fan service

This is the only part with admin rights (it runs as LocalSystem), and it is only there if you install it.

- Installing it asks for admin approval once. The approved step holds the fingerprint of each file it just built, copies them to a folder only admins can change, and checks them there before installing. It can't protect you if another program had already changed the source code or build tools on your PC.
- It accepts four requests, "status", "set curve", "set laptop mode" and "set battery care", over a local pipe. Access from other computers is denied.
- Anyone signed in at the PC, and any program they run, can make those requests. The worst they can do is choose a different curve within the safety minimums, one of the maker's four modes, a processor watt limit from 20 W up to the maker's own, or one of its three charge levels.
- It writes only to the 96-byte fan curve table, the settings behind the maker's four modes, and the battery care setting. It does this only on tested models, uses only the maker's own values for modes and charging (or a lower watt limit), and checks what it wrote.
- Before a faster mode gets its full power, its fan curve must be loaded and confirmed. Until then the processor is held to 45 W.
- It removes any watt limit it set when the service is stopped.
- It reads the maker's fan curves from Program Files, where only an admin can change them. If they are missing, it leaves the laptop's mode alone.
- It saves your laptop's own curve before changing anything, and won't change the fans if that can't be saved. It puts the curve back when you turn custom control off or stop the service. After a crash, the service restarts and carries on with your choice. When Windows shuts down, it leaves the fans as they are.
- GreenAnt checks with Windows that it's talking to the real service, not another program using its name.
- Its files are in Program Files, so only an admin can change them. Its saved state can only be opened by Windows and admins.

These are design choices, not a guarantee. In December 2026 AI reviewers checked the app, service and website, and what they found was fixed or is described here. No human security firm has audited it. The downloads aren't signed yet, so Windows may warn you about them.

## Reporting a problem

Please use **Report a vulnerability** on this repository's Security tab, not a public issue.
