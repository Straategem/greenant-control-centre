# Working on GreenAnt

Rules for anyone changing this code, whether a person or an AI tool. They replace any tool-specific rules file: point your tool here.

Start with [HANDOFF.md](HANDOFF.md) for the current state, [ARCHITECTURE.md](ARCHITECTURE.md) for how it fits together and [DECISIONS.md](DECISIONS.md) for why.

## Before you finish any change

```
node verify.mjs --quick    # while you work
node verify.mjs            # before you commit
node verify.mjs --rehearse # also, if you touched rust/update, rust/app/src/updates.rs or rust/app/src/main.rs
```

Read the summary at the end: a check that couldn't run is listed as SKIPPED, which isn't a pass.

## Rules that must not be broken

**Privacy**
- Nothing about a person or their computer is collected or sent. No telemetry, accounts or crash uploads.
- Only `rust/update` may contain network code. It can only fetch, and only from the addresses `check-privacy.ps1` allows. Don't loosen that script to make a change pass.
- GreenAnt stays offline until the person chooses to check for updates. Its Windows Update button asks Windows to look for drivers, and Windows makes that connection.
- Never put machine reports, logs, settings files, user names or local paths in the repository, an issue or a commit.

**Safety of the computer**
- The app never asks for admin rights. Anything that needs them belongs in the optional service in `fanservice`, which accepts four requests and nothing else.
- Fan curves only ever get safer: both `rust/core/src/fans.rs` and `shared/FanCurve.cs` enforce minimum speeds. Watt limits only go below the maker's.
- Fan, watt and charge control is allowed only on models in `shared/TestedModels.cs`, which the service enforces. Keep `tested_model` in `rust/core/src/fans.rs` the same. Add a model only after testing its table layout and restore on the real machine.
- Save the way back to disk before changing anything, and restore exactly what was there.
- Don't guess at undocumented firmware settings. A wrong graphics switch can leave a black screen.

**Agreement**
- Nothing changes until the person accepts the risk notice. The optimiser and AI agents also need full control to be agreed to.
- A backup file can't agree, go online or turn on a record for someone. See `take_undo` in `rust/core/src/settings.rs`.

**Updates**
- Nothing is used before its signature is checked, and nothing installs unless the person asks.
- Never remove a key from `rust/update/src/keys.rs` while versions in use trust only that key.
- The private signing key never goes in this repository, GitHub, the website, a log or a chat.
- The `rehearsal` feature is for practice only. It must never be in a release.

**Licences**
- No code from a laptop maker's software, and no GPL code. This project is MIT.

## Code style

- Match the file you're in. The code is compact: short related statements share a line. **Don't run `cargo fmt` on it**, because it would rewrite nearly every file and hide the real change.
- Clippy's bug and performance rules fail the build. Its style and complexity groups are off in `rust/Cargo.toml`.
- Compiler warnings are errors.
- Keep decisions in `rust/core` or `rust/app/src/brain.rs`, where they can be tested without hardware. Keep hardware access in `rust/hw`. The window only shows things and passes on requests.
- Every `unsafe` block calls a documented system function, checks its result and frees what it opened.
- Comments explain why, in plain words. Don't repeat what the code says.
- New dependencies need a good reason. Turn off default features.
- Check everything that comes from outside: see "Contracts" in [ARCHITECTURE.md](ARCHITECTURE.md). Clamp or refuse it, and never trust a caller to have done so.

## Words people see

- Plain, short and calm, with British spelling (colour, optimise). Say what happened and what to do next.
- Be honest: say when something is untested, unsupported or didn't work.
- The name is GreenAnt. "Battery Saver", "Quiet", "Balanced" and "Performance" are the mode names. The laptop's own names (Office, Balance, Turbo, Custom) are different: see `rust/core/src/mode.rs`.
- Support and bug links go to this repository's GitHub pages, nowhere else.
- Keep the credit "Made with ♥ by Straategem".

## Tests

- Name a test as a sentence about behaviour, such as `a_crash_on_battery_loses_nothing`.
- A bug fix comes with a test that failed before it.
- Use the pretend computers, not the real one: `Rig` in `rust/app/tests/brain.rs`, `rust/app/src/demo.rs`, and the made-up Linux and Mac readings in `rust/hw/tests/other_systems.rs`.
- If a test in `rust/core/tests/contracts.rs` or the signed-list test in `rust/update/tests/updates.rs` fails, the change breaks files or copies people already have. Fix the change, not the fixture.

## Git and versions

- Work on a branch. `main` is what people see on GitHub, and isn't force-pushed.
- Commit messages say what changed and why in one plain sentence.
- **Versions stay on 0.5.x-beta until the owner says otherwise.** The title in the app, the website and `README.md` says "0.5 BETA". The app's number is set in `rust/Cargo.toml`, and `README.md` mentions it. The service has its own in `fanservice/GreenAnt.FanService.csproj`.

## Ask the owner first

Publishing a release, deploying the website, spending money, making a repository public or private, adding admin rights or network access, and anything that changes a real computer's boot, graphics mode or firmware. Never send email or chat messages on the owner's behalf.

## Releasing

Only the owner can do this, because it needs the signing key on their computer.

1. Set the version in `rust/Cargo.toml` and `README.md`, run any `cargo` command to refresh `rust/Cargo.lock`, and add an entry to the top of `rust/update/releases.json`.
2. Run `node verify.mjs --rehearse`, merge to `main` and wait for GitHub's checks.
3. Tag that commit locally as `v0.5.x-beta` and push the tag. Never fetch tags from GitHub first: the signing step trusts the local one.
4. GitHub builds a draft release. Check its files, then publish it.
5. In PowerShell 7, with GitHub's `gh` tool signed in, run `.\sign-update.ps1 -Version 0.5.x-beta -Out <website>\public\updates\latest.json`. It refuses files that weren't built from the tagged commit.
6. In `rust`, run `cargo run -p greenant-update --example live -- <empty folder> <that latest.json>`, which checks the list and download with the app's own code.
7. In the website repository, move the links in `public/download.html` to the new version, deploy, then repeat step 6 without the file name to check the live copy.
