# Privacy

GreenAnt collects nothing and sends nothing.

- It contains no network code: no telemetry, crash reports, update checks or accounts.
- Your settings are stored in `data\settings.json` beside the app, on your PC only.
- Battery history is **off** unless you turn it on. It is saved to `data\battery-history.csv`, on your PC only. It holds the time, battery level, power draw, mode and graphics state.
- The Donate button opens the project's Ko-fi page in your own browser, only when you click it. GreenAnt sends nothing, and Ko-fi's own privacy policy applies there.
- Battery health is read from the battery when needed. Only the last warning level is saved, in your settings.
- Colours you choose for Windows Dynamic Lighting devices are also saved in Windows' own lighting settings.
- The optional fan service stores your fan curve and the laptop's original curve in its own folder under Program Files. It has no network code.
- Uninstalling leaves that folder for you to delete.

Building from source uses Microsoft's .NET tools, which download a few Microsoft libraries from NuGet and have their own telemetry setting. `install.ps1` turns that telemetry off for its own build.
