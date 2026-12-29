# Security

## How GreenAnt limits risk

- Runs as a normal user. It never asks for admin rights and installs no driver or service.
- Opens no ports and makes no connections.
- Never writes to laptop firmware.
- Loads its system libraries only from the Windows system folder.
- Changes only its own power plan, and records your settings before switching so it can put them back.
- Uses one dependency outside .NET itself: Microsoft's `System.Management`.

These are design choices, not a guarantee. The code has not had an independent security audit.

## Reporting a problem

Please use **Report a vulnerability** on this repository's Security tab, not a public issue.
