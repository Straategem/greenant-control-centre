# Decisions

Choices already made, and why. Please don't undo one without a new reason.

## The app

**Rust and egui, as one program for three systems.** The first version was C# and WPF, which only runs on Windows. Rust gives one codebase, one file to install and no runtime. egui draws everything itself, so the app looks the same everywhere and tests can click through it without a screen.

**The brain is separate from hardware.** `rust/app/src/brain.rs` returns jobs instead of doing them. Battery, fan and crash behaviour can then be tested in milliseconds without risking a laptop.

**The older C# app is gone.** It was removed in 0.5, and only the service in `fanservice` is still C#. The old code is in Git's history before 0.5.

**Settings keep the C# app's format.** PascalCase names and modes stored as numbers let people upgrade without losing anything. That's also why new settings need a safe default.

**No `cargo fmt`.** The code is deliberately compact. Formatting it would touch nearly every file.

## Safety

**No admin rights in the app.** Fan, watt and charge control need them, so they're in a small optional service that people choose to install. A problem in the window, lights or updater can't become an admin problem.

**The service stays in C# for now.** Windows' hardware interface was easiest to test there, and it works on real hardware. Moving it to Rust is planned, mainly so people don't need the .NET SDK.

**Safety limits exist twice.** The app and service both enforce them, because the service can't trust whoever is calling.

**A list of tested models, not guesses.** Fan tables differ between laptops, and a wrong write could overheat one.

**GreenAnt doesn't switch graphics chips.** The setting is undocumented, needs a restart and can leave a black screen. It explains how, and checks for a second Windows install and a missing Intel driver. Hybrid mode gives most of the battery benefit without switching each time.

**Nothing is written to a light's own memory.** That can wear it out or break it. For Windows Dynamic Lighting, the colour is also saved in Windows' settings, so it stays.

**No OpenRGB code.** It supports many more devices, but its licence doesn't fit this MIT project.

**No key hooks or game overlay.** They would see private input and can upset anti-cheat software. Mode shortcuts use Windows' own registration for four key combinations.

## Privacy and the AI agent

**No telemetry.** It's a promise to users, and a script checks for network code on every change.

**Offline until asked.** Checking for updates reveals an internet address to the website, so the person decides.

**The AI agent uses MCP over stdin and stdout.** No port is opened, so web pages and other computers can't reach it. Requests reach the running app as small files, because only one copy may control the computer.

**The optimiser uses fixed rules, not an online AI.** It works offline, gives the same answer each time and can be undone.

## Updates

**Our own updater.** Three systems, one small program and strict rules about where it connects made a small updater simpler to check than a general one. Its security parts are standard: Ed25519, SHA-256 and TLS from `aws-lc-rs` and `rustls`.

**The list is signed away from GitHub and Cloudflare.** Taking over either one isn't enough to send people a fake update.

**The old version installs the new one.** If a new version is broken, something that works is still there to put things back.

**No forced updates or administrator rules.** GreenAnt is for one person on their own computer. Old versions can be marked unsupported, which shows a warning.

**Release files aren't signed for Windows or macOS yet.** The certificates cost money every year, so people see a warning on the first install.

## Website

**Plain HTML and CSS on Cloudflare.** With no scripts, cookies or trackers there's little to attack, and it matches the app's privacy promise. The source is private and the app is public, by the owner's choice.

**Donations go through Ko-fi.** GreenAnt never handles payments. The download page suggests a monthly donation, and always offers the free download.
