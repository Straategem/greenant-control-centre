# Security

## How GreenAnt limits risk

- The app runs as a normal user, never asks for admin rights and installs no driver.
- Opens no ports and makes no network connections.
- Built-in lights are changed for the session only. Nothing is saved to the light controller's memory.
- Loads its system libraries only from the Windows system folder.
- Changes only its own power plan, and records your settings before switching so it can put them back.
- Uses only Microsoft's own libraries outside .NET itself.

## The optional fan service

This is the only part with admin rights (it runs as LocalSystem), and it is only there if you install it.

- It accepts two requests, "status" and "set curve", over a local pipe. Access from other computers is denied.
- Anyone signed in at the PC, and any program they run, can make those requests. The worst they can do is choose a different curve, within the safety minimums.
- It writes only to the 96-byte fan curve table, only on tested models, and checks what it wrote.
- It saves your laptop's own curve before changing anything, and restores it when turned off, stopped or after a crash.
- Its files are in Program Files, so only an admin can change them.

These are design choices, not a guarantee. The code has not had an independent security audit.

## Reporting a problem

Please use **Report a vulnerability** on this repository's Security tab, not a public issue.
