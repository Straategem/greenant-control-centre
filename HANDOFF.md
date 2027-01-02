# Handoff

The state of GreenAnt on 2 January 2027, for whoever works on it next. Read [AGENTS.md](AGENTS.md) for the rules, [ARCHITECTURE.md](ARCHITECTURE.md) for how it works and [DECISIONS.md](DECISIONS.md) for why.

## Current status

- **Released:** 0.4.1-beta, for Windows, macOS and Linux. It's tag `v0.4.1-beta` on `main`.
- **Branch:** `chore/handoff-prep`. It adds these documents, `verify.mjs`, more tests and stricter checks on AI agent requests. It also contains the one commit from `feature/updates` that isn't on `main` yet (`rust/update/examples/live.rs`).
- **Unfinished code:** none. The open work is in the tasks below.

**Finished:** the scan, dashboard, four modes, automatic Battery Saver, lights, game profiles, optimiser, AI agent connection, signed updates, and the optional Windows service for fans, watts and charging.

**Partly there:**
- macOS and Linux do less than Windows. See "What works where" in [README.md](README.md).
- The service works on one laptop model.
- Hybrid graphics: GreenAnt gives advice and checks for known problems, but doesn't switch.

**Never tested on real hardware:** a Mac or Linux gaming PC, a desktop PC, AMD graphics, the AI connection inside a real AI app, and 0.4.x while unplugged.

## Set up and run

You need [Git](https://git-scm.com), [Rust](https://rustup.rs) 1.94 or later and [Node](https://nodejs.org) 20 or later. For every check, also install PowerShell 7, `cargo install cargo-audit --locked`, and on Windows the [.NET 10 SDK](https://dotnet.microsoft.com/download).

```
git clone https://github.com/Straategem/greenant-control-centre
cd greenant-control-centre
git switch chore/handoff-prep     # until it's merged
node verify.mjs --quick
```

- **Settings to fill in:** none. There's no `.env` file to make. `.env.example` lists a few optional variables.
- **Database:** none, so there's nothing to migrate or seed. The pretend computer below is the sample data.

Run these from the `rust` folder:

```
cargo run -p greenant -- --demo            # a pretend computer: the safe way to look around
cargo run -p greenant                      # the real thing: it can change this computer once you accept the notice
cargo test -p greenant --test brain        # one group of tests
cargo run -p greenant-hw --example look    # what GreenAnt can read here. Don't share the output
```

Before you commit, run `node verify.mjs` from the top folder.

| Check | Where it runs |
|---|---|
| Secrets, document links, network code, lint, types, Rust tests, known security problems | Everywhere, also with `--quick` |
| C# service and older C# app | Windows, full run |
| Production build and the real window with a pretend computer | Everywhere, full run |
| Real updates between practice copies | With `--rehearse` |

## Next tasks

In priority order.

### 1. Make the sliders hard to knock

A stray click or drag can change a watt limit without the person noticing. This has happened in real use: a saved 25 W Battery Saver limit went back to "no limit". The exact cause wasn't caught, so reproduce it first.

- **Files:** `slide` in `rust/app/src/window.rs`, tests in `rust/app/tests/window.rs`.
- **Done when:** a stray click on the track doesn't change a watt limit; dragging the handle and the keyboard still do; a changed limit says so and offers a way back; and a test that fails today proves it.

### 2. Get the most from hybrid graphics

This is the owner's top priority: much longer battery life. It needs the owner to turn on Hybrid in their laptop maker's app first. Don't do that for them.

- **Files:** `rust/hw/src/windows.rs`, `rust/app/src/brain.rs`, the Battery page in `rust/app/src/window.rs`.
- **Done when:** unplugging while a program keeps NVIDIA awake shows one clear message naming it; the person can set a program to use the low-power chip through Windows' own per-app graphics setting; every such change can be undone; and measured watts before and after are recorded in `BACKLOG.md`.

### 3. Move the optional service to Rust

- **Files:** `fanservice`, `shared`, `install-fan-control.ps1`, and a new crate beside `rust/hw`.
- **Done when:** it answers every message in `rust/core/tests/fixtures/service.json` the same way; every case in `tests-service/Program.cs` has a Rust equivalent; access rules on the pipe are unchanged; it needs no .NET SDK; and it has run on the tested laptop, including restoring the original fan curve.

### 4. Add a tray icon on Linux

Closing the window currently quits, so automatic Battery Saver stops.

- **Files:** `rust/app/src/tray.rs`, `rust/app/src/main.rs`.
- **Done when:** it works on GNOME (with its tray extension) and KDE; where there's no tray, closing still quits; and no new network-capable dependency is added.

### 5. Retire the older C# app

- **Files:** `src`, `core`, `cli`, `tests`, `tests-core`, `install.ps1`, `uninstall.ps1`, `verify.mjs`, `README.md`, `.github/workflows/check.yml`.
- **Done when:** the owner has agreed; a tag marks the last commit that had it; `shared` and the service still build; and `README.md` no longer mentions it.

More ideas are in [BACKLOG.md](BACKLOG.md).

## Known problems and things to watch for

**Open**
- **Sliders are easy to knock.** See task 1.
- **Two CodeQL alerts** (invalid pointer access, in `rust/hw/src/windows.rs`). Both pointers come from Windows and are checked before use, so they look like false alarms. They're left open for a second opinion.
- **Three Linux parts are unmaintained** (`zbus_names`, `zvariant`, `zvariant_derive`). `cargo audit` lists them as warnings. They have no known security hole and no replacement yet.
- **Two Dependabot pull requests** update GitHub's `checkout` and `setup-dotnet` actions. Review and merge them.
- **GitHub doesn't require checks to pass** before a merge to `main`. Look before you merge.
- **The installed service can be older than the code.** Updates don't replace it. The installer must be run again.
- **Downloads aren't signed** for Windows or macOS, so the first install shows a warning.

**Easy to trip over**
- GitHub uses the newest Rust, whose lint can be stricter than yours. Run `rustup update` if a check fails only there.
- Mac and Linux code isn't compiled on Windows. Push your branch and wait for GitHub before you merge.
- Don't run `cargo fmt`. See [DECISIONS.md](DECISIONS.md).
- If the repository is in a synced or deeply nested folder, set `CARGO_TARGET_DIR` to a short path elsewhere. Windows' path limit causes odd errors otherwise.
- Only one GreenAnt runs at a time. Starting a second shows the first one's window. `--demo` is separate.
- The window checks need a screen and graphics driver. GitHub's Windows machines have none, so there the picture step may fail without failing the job.
- The rehearsal opens and closes real windows, and isn't run on GitHub's Windows machines. Run it by hand on Windows.
- Never fetch tags before signing a release. See "Releasing" in [AGENTS.md](AGENTS.md).
- Changing graphics mode on a laptop with two copies of Windows can start the other copy. That's why GreenAnt warns about it.

**Flaky tests:** none known.

## Starter prompt for the next AI

Paste this into ChatGPT, Codex or another coding agent that can open the repository:

```
You're taking over GreenAnt, an open-source control centre for gaming PCs, written in Rust:
https://github.com/Straategem/greenant-control-centre (branch chore/handoff-prep, or main once it's merged).

Before changing anything, read AGENTS.md, ARCHITECTURE.md, DECISIONS.md and HANDOFF.md, in that order.
AGENTS.md has rules on privacy, hardware safety and releases that you must not break.

Then run `node verify.mjs --quick` and tell me the result, including anything it skipped.
After that, start on task 1 under "Next tasks" in HANDOFF.md. Work on a new branch, write a failing test first,
and run `node verify.mjs` before you commit. Use `--demo` to look at the app, so you don't change a real computer.

Ask me before publishing a release, deploying the website, spending money, or anything that changes
a computer's boot, graphics mode or firmware. Keep the version on 0.4.x-beta.
```
