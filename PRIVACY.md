# Privacy

GreenAnt collects nothing about you.

- It has no telemetry, crash reports or accounts.
- **It stays offline until you choose to check for updates.** GreenAnt asks once. If you say yes, it checks once a day, or weekly, and when it starts, at most once an hour. If a check fails, it tries again an hour later. If you say no, it goes online only when you press **Check for updates** or **Download**.
- An update check asks `greenant.app` for one fixed file, the same for everyone. It sends no version, system, identifier or settings. Downloads come from GitHub. Like any website, Cloudflare (which hosts greenant.app) and GitHub can see your internet address, and GitHub can see which download you chose.
- **Check Windows Update** on the My PC tab asks the Windows Update built into Windows to look for drivers. Windows then contacts Microsoft, as it does for its own updates. This only happens when you press the button. GreenAnt itself connects to nothing for this.
- The scan of your PC stays in memory and is never saved. **Copy report** puts it on your clipboard, with models and driver versions but no serial numbers, user names or network addresses. A device you have named yourself could show that name, so read it before you share it.
- Buttons for driver pages open the maker's site in your own browser, only when you click them.
- **AI agents are off unless you turn them on.** If you do, the AI app you connect can read this computer's model, main devices, temperatures, battery, settings, busy programs and startup programs. GreenAnt hands these to that app on your computer and sends nothing itself, but the AI's maker may receive them under its own privacy policy. Requests pass through small files in the `agent` folder beside your settings and are deleted straight away.
- Your settings are stored in `settings.json` on your computer only. The folder is `%LOCALAPPDATA%\GreenAnt` on Windows, `~/Library/Application Support/GreenAnt` on a Mac and `~/.config/GreenAnt` on Linux, or a `data` folder beside the app if there is one.
- Battery history is **off** unless you turn it on. It is saved to `battery-history.csv` in the same folder. It holds the time, battery level, power draw, mode and graphics state.
- A downloaded update, and a copy of your settings from just before it was installed, are kept in the `updates` folder beside your settings.
- For games, GreenAnt compares the names of running programs with your list. The names are not saved or sent anywhere. Only the games you add are kept, in your settings.
- If something goes wrong, the details go in `errors.log` in the same folder. You can read or delete it at any time.
- The Donate button opens the project's Ko-fi page in your own browser, only when you click it. GreenAnt sends nothing, and Ko-fi's own privacy policy applies there.
- Battery health is read from the battery when needed. Only the last warning level is saved, in your settings.
- A settings backup is a file saved in your home folder when you press the button. It lists your games and light devices, so look through it before you share it.
- Colours you choose for Windows Dynamic Lighting devices are also saved in Windows' own lighting settings.
- The optional fan service stores your fan curve and the laptop's original curve in its own folder under Program Files. It has no network code.
- Uninstalling leaves that folder for you to delete.

GitHub can see that a download happened, as with any website. Building from source uses Rust's tools, which download the open source parts listed in `rust/Cargo.lock`. The optional service is built with Microsoft's .NET tools, and its installer turns their telemetry off.
