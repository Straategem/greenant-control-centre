# Privacy

GreenAnt collects nothing and sends nothing.

- It contains no network code: no telemetry, crash reports, update checks or accounts.
- Your settings are stored in `data\settings.json` beside the app, on your PC only.
- Battery history is **off** unless you turn it on. It is saved to `data\battery-history.csv`, on your PC only. It holds the time, battery level, power draw, mode and graphics state.
- Uninstalling leaves that folder for you to delete.

Building from source uses Microsoft's .NET tools, which download one library (`System.Management`) from NuGet and have their own telemetry setting. `install.ps1` turns that telemetry off for its own build.
