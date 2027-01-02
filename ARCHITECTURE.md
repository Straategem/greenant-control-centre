# Architecture

GreenAnt is a desktop app. It has **no server, database, web API, webhooks or user accounts**. Everything happens on the person's computer, except an optional check for updates. On Windows there is also a button that asks Windows Update for newer drivers. Windows makes that connection, not GreenAnt.

## The whole system

```mermaid
flowchart LR
  person([Person]) --> window
  subgraph computer[The person's computer]
    subgraph app[GreenAnt app, normal user rights]
      window[Window and tray] -- Do --> runner[Runner, background thread]
      runner -- View --> window
      runner <--> brain[Brain and core: decisions and safety rules]
      runner --> hw[hw: power, screen, battery, lights, sensors]
      runner --> update[update: the only network code]
    end
    runner <--> files[(settings.json and other local files)]
    ai[The person's AI app, optional] -- MCP over stdin and stdout --> bridge[greenant --agent]
    bridge -- small request files --> runner
    hw <-- named pipe, JSON lines --> service[GreenAntFan service, optional, admin rights, tested laptops]
    service --> firmware[Fan, watt and charge controls]
  end
  update -- HTTPS, signed list --> site[greenant.app on Cloudflare]
  update -- HTTPS, downloads --> github[GitHub Releases]
```

## Folders

| Folder | What it is |
|---|---|
| `rust/core` | Decisions and safety rules: modes, settings, fan limits, games, heat. No hardware access |
| `rust/hw` | Reads and changes the computer, with one file each for Windows, Linux and macOS |
| `rust/app` | The window, tray, background worker, optimiser and AI agent connection |
| `rust/update` | Finds, checks and installs updates. The only part that goes online |
| `rust/no-browser` | Replaces a dependency that could open web pages, so only GreenAnt's own fixed links can |
| `fanservice` | The optional Windows service in C#, and the only part with admin rights |
| `shared` | C# safety rules used by the service and the older app |
| `tests-service` | Tests for the service, with a pretend fan controller |
| `src`, `core`, `cli`, `tests`, `tests-core` | The older C# app (0.2) and its tests. Kept for reference, still checked, not released |
| `.github/workflows` | `check.yml` runs on every push. `release.yml` builds downloads from a version tag |

The website is in a separate private repository. It's plain HTML and CSS on Cloudflare, with no scripts.

## How a click becomes a change

1. `rust/app/src/window.rs` draws a `View` and turns clicks into `Do` messages. It changes nothing itself.
2. `rust/app/src/runner.rs` passes them to the brain on a background thread. It also reads the computer once a second, or every three seconds while the window is hidden.
3. `Brain` in `rust/app/src/brain.rs` decides what to do, using `Engine` in `rust/core/src/engine.rs`. It returns `Job`s, such as painting a light or asking the service for a mode.
4. The runner does slow jobs on other threads, and their results come back as messages.
5. Settings are saved and a new `View` is published for the window.

`Engine` talks to the computer through the `Machine` trait. `ThisPc` in `rust/hw` is the real one, and tests use pretend ones.

## State

There's no database and nothing to migrate. Files are in a `data` folder beside the program if one exists, otherwise:

- Windows: `%LOCALAPPDATA%\GreenAnt`
- Linux: `$XDG_CONFIG_HOME/GreenAnt` or `~/.config/GreenAnt`
- macOS: `~/Library/Application Support/GreenAnt`

| File | Contents |
|---|---|
| `settings.json` | Choices, plus what's needed to undo GreenAnt's own changes after a crash |
| `settings.json.bad` | A damaged settings file, kept aside |
| `settings-new.json` | Used instead when `settings.json` exists but can't be read, so it's never overwritten |
| `battery-history.csv` | Only if turned on. Trimmed at about 4 MB |
| `errors.log` | Local errors, with the home folder's path removed |
| `agent` | Requests from an AI agent, deleted as they're read |
| `updates` | Downloads and the result of the last update |

Settings backups go in the home folder, only when the person asks for one. While installing, an update uses a `.greenant-update` folder beside the program.

Settings are written beside the old file and swapped in, so a crash can't leave half a file. Missing or damaged entries fall back to safe defaults, which is how older files keep working. The service keeps its own state in a folder only Windows and admins can open.

## Contracts

Everything from outside is checked in code, and tests hold each format in place.

| From | Format | Checked by | Held in place by |
|---|---|---|---|
| Settings and backup files | JSON | `Settings::clean` and `read_backup` in `rust/core/src/settings.rs` | `rust/core/tests/contracts.rs` |
| AI agent | MCP tools with JSON Schema | `fits` in `rust/app/src/agent.rs`, then ranges again in `rust/app/src/brain.rs` | `rust/app/tests/agent.rs` |
| App to service | One JSON line each way over a named pipe | `fanservice/Program.cs`, `fanservice/FanKeeper.cs`, `shared/FanCurve.cs` | `rust/core/tests/fixtures/service.json`, read by both the Rust and C# tests |
| Service to app | The same | `read_reply` in `rust/hw/src/service.rs` | The same |
| Update list | Signed JSON | `read` and `judge` in `rust/update/src/list.rs` | `rust/update/tests/updates.rs` and a real published list |
| Update download | Size and SHA-256 from the signed list | `genuine` in `rust/update/src/fetch.rs` | `rust/update/tests/updates.rs` |

## Who is allowed to do what

There's no sign-in. Permission works like this:

- **The person:** accepts the risk notice before anything changes, and agrees to full control before the optimiser can act.
- **An AI agent:** needs full control and its own switch. `Brain::agent` checks both on every request. It can use eight fixed tools, with no files, commands or drivers among them.
- **The service:** accepts local, signed-in users only and refuses network connections. The app checks that the pipe really belongs to the installed service.
- **Other programs running as the same person** could write a request file or edit the settings, as they could change any of that person's files. The limits still apply to them.

## Updates

1. The app fetches `latest.json`, checks its Ed25519 signature, and refuses a list older than one it has already seen.
2. It downloads from GitHub, continuing after a break, and checks size and SHA-256.
3. When the person chooses to install, it checks the download again, unpacks it beside the program and runs the new copy with `--version`.
4. The old version then starts a helper, closes, swaps the program and opens the new one.
5. If the new one doesn't report itself healthy within a minute, the helper puts the old program and settings back.

The optional service isn't updated this way. See [SECURITY.md](SECURITY.md) for what this protects against.

## Building and releasing

`check.yml` tests Windows, Linux and macOS on every push. A `v*` tag makes `release.yml` build all three downloads with a signed record of their origin, as a draft release. The update list is then signed on the owner's computer and published with the website. The steps are under "Releasing" in [AGENTS.md](AGENTS.md).
