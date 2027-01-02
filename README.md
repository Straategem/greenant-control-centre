<img src="docs/logo.png" width="96" alt="GreenAnt logo: a green ant">

# GreenAnt Control Centre (BETA)

A free, open-source control centre for gaming laptops and PCs. Full speed when you're plugged in, and far less power use when you're not.

It runs on Windows, macOS and Linux, and is written in Rust. What it can change depends on what each system allows: see the table below.

**Website: [greenant.app](https://greenant.app)**

GreenAnt has no accounts, no adverts and no telemetry. It collects and shares nothing about you or your PC. It stays offline unless you let it check for updates.

> **Beta (0.4.1-beta): a work in progress, so expect rough edges.** Tested on one laptop so far: an AfterShock Rift 16X with an Intel i9-14900HX and an RTX 4090. Reports from other models are very welcome.

## What it does

- **My PC:** looks over your computer the first time you open it. It lists your main devices and lights, points out faults and old graphics drivers, and shows newer drivers that Windows Update has for your hardware. You choose what to install.
- **First-run scan:** shows what was found on your computer and which controls GreenAnt has there, then asks whether you agree to full control. You can say no and still use everything by hand.
- **Updates:** GreenAnt can check daily or weekly, or only when you ask. Updates are signed, download in the background and install when you say so. If a new version doesn't start, your old one comes back by itself.
- **Optimise:** choose longest battery, everyday or most speed. GreenAnt lists the changes first, makes them together, and can put everything back with one click. It uses fixed rules on your computer, not an online AI.
- **Your own AI agent (optional):** an AI app that supports MCP, such as Claude, can read your computer's status and tune it with the same controls and limits. It's off until you agree and turn it on. See below.
- **Live dashboard:** graphics, processor, memory and drive use, plus NVIDIA temperature, power and video memory.
- **Usage graphs:** the last three minutes of graphics, processor, memory, drive, temperature and power. They are never saved.
- **Four modes:** Battery Saver, Quiet, Balanced and Performance.
- **Processor watt limits:** set how much power the processor may use in each mode, on tested models with the optional service. Battery Saver starts at 25 W.
- **Automatic battery saving:** when you unplug, it turns off processor turbo, favours efficient cores, drops the laptop screen to 60 Hz, lowers brightness and slows background apps. Your own settings come back when you plug in, even after a crash.
- **Battery monitor:** power draw in watts and time left, based on what your laptop is really using.
- **Graphics check:** warns you when the NVIDIA chip can't sleep, a common cause of poor battery life. Before you change graphics mode, it also checks for a second Windows install and a missing Intel driver.
- **What's using the processor:** the busiest programs right now, so you know what to close.
- **What's keeping NVIDIA awake:** lists the programs using the NVIDIA chip.
- **Battery health:** shows how much charge your battery holds compared with new, and warns you once when it drops below 80%, and again below 60%.
- **Battery care:** a charge reminder at 20% and tips on any laptop. On tested models with the optional service, also a charge limit with three levels and a one-time full charge.
- **Battery report:** compares your real power use in different set-ups, if you turn on battery history.
- **RGB lighting:** finds your lights by itself, shows a picture of each device in its colour, and sets each one separately with a colour picker. Works with devices that support Windows Dynamic Lighting, and with the ITE keyboard and light bar controllers built into some Uniwill/Tongfang laptops.
- **Lighting profiles:** save the colours and brightness of all your lights under a name, and switch between them.
- **Custom fan curves (optional, tested models only):** drag the points to set your own curve. See below.
- **Game profiles:** pick a mode, lighting profile and screen rate for each game. They switch on while it runs and back off when you quit, only while plugged in. GreenAnt looks at program names only and never touches the game.
- **Heat warnings:** tells you when the processor or graphics card stays too hot, not on short spikes. Processor temperature needs a tested model with the optional service.
- **Drive health:** warns you if Windows thinks a built-in drive is failing.
- **Mode shortcuts (optional):** Ctrl + Alt + F1 to F4. GreenAnt only hears those four combinations.
- **Lights that follow:** colours can follow your mode, battery level or temperature. Your own colours are kept.
- **Settings backup:** save your modes, games and lighting to a file, and restore them later or on another laptop.
- **Startup apps:** switch off programs that start with Windows, using the same setting as Task Manager, so nothing is deleted.
- **Light and dark modes.**
- **Performance button:** follows the button, and on tested models with the optional service also sets the laptop's own mode and the button's light. Works on some Uniwill/Tongfang-built laptops (sold by AfterShock, XMG, Eluktronics and others) when the maker's software is installed.

## What it can't do yet

- **Install drivers for you.** It opens the right Windows setting or the maker's own driver page.
- **See lights on memory, motherboards and graphics cards,** or control USB devices without Windows Dynamic Lighting. It lists USB devices that may have lights, so you know what it found.
- **Graphics power limits, and fans or processor limits on untested models.** These are different on every brand. Keep your maker's app installed for them.
- **Swap graphics chips instantly.** On most laptops that is a firmware setting that needs a restart. With hybrid graphics turned on, Windows can let the NVIDIA chip sleep by itself.
- **Temperature and power for AMD or Intel graphics.** Usage still works.

> [!WARNING]
> **Use GreenAnt at your own risk.** It can change power, fan, charging and lighting settings on your computer. It's free beta software. As far as the law allows, we're not responsible for hardware damage, lost data or any other problem it may cause. The app asks you to accept this before it changes anything.

## What works where

| | Windows 11 | Linux | macOS |
|---|---|---|---|
| Scan, driver advice, live graphs, battery health | Yes | Yes | Yes, with fewer readings |
| Battery Saver, modes | Yes | Yes, with power-profiles-daemon | Dims the screen on battery. macOS manages the rest itself |
| Slow down background apps | Yes | No | Yes |
| RGB lights | Dynamic Lighting and built-in ITE lights | Lights the kernel has drivers for | No |
| Fans, watt and charge limits | Tested models, with the optional service | No | No |
| Tray icon | Yes | No, closing the window quits | Yes |

The Linux and Mac versions are tested on GitHub's machines, not yet on real gaming computers.

## Install

**[Download it from Releases](https://github.com/Straategem/greenant-control-centre/releases)**. It never asks for admin rights. The downloads aren't signed yet, so your system will warn you the first time.

- **Windows 11:** unzip `GreenAnt-windows.zip` somewhere it can stay, such as your user folder, and open `GreenAnt.exe`. If Windows warns you, choose **More info**, then **Run anyway**. If Smart App Control blocks it, build it yourself instead of turning that off.
- **macOS 11 or later:** unzip `GreenAnt-mac.zip`, move GreenAnt to Applications and open it. Then go to System Settings, **Privacy & Security**, and choose **Open Anyway**.
- **Linux:** unpack `GreenAnt-linux.tar.gz` and run `./install.sh`. It installs for you only. `./install.sh --remove` takes it off again.

To start it when you sign in, tick the box on the **Startup** page. To remove it, untick that box, choose **Quit GreenAnt** from the tray icon, and delete the program.

**Check a download.** GitHub builds every file from this public code. With [GitHub's command line tool](https://cli.github.com), `gh attestation verify GreenAnt-windows.zip --repo Straategem/greenant-control-centre` proves where it came from.

**Build it yourself** with [Rust](https://rustup.rs) 1.94 or later:

```
git clone https://github.com/Straategem/greenant-control-centre
cd greenant-control-centre/rust
cargo build --release -p greenant
```

In Battery Saver on battery, Windows turns the screen off after 3 minutes and sleeps after 10.

**Coming from 0.2?** That was a separate Windows app, still here in `src` and installed with `install.ps1`. The two never run at the same time.

## Fan, laptop mode, watt limit and charge control (optional)

These need admin approval, so they are in a separate, small Windows service that you choose to add. It needs the [.NET 10 SDK](https://dotnet.microsoft.com/download) to build. From a copy of this code:

```powershell
.\install-fan-control.ps1
```

- **Tested models:** AfterShock Rift 16X. On anything else it refuses to change anything.
- It enforces minimum fan speeds as temperatures rise, and always runs at 100% at the top.
- Changing the laptop's mode also loads your laptop maker's own fan curve for that mode. This needs the maker's app installed.
- Watt limits can only go below the maker's own limit for each mode, never above it.
- The laptop runs the curve itself, so the fans still respond to heat if GreenAnt or Windows stops.
- Turning it off, stopping the service or running `uninstall-fan-control.ps1` puts your laptop's own curve back.

Fan control changes how your laptop cools itself. Use it at your own risk and keep an eye on temperatures. We're not responsible for any hardware damage.

## Let your AI agent tune it (optional)

1. On the **Optimise** page, agree to full control and tick **Let my AI agent use GreenAnt**.
2. Click **Copy the setup for my AI app** and paste it into your AI app's MCP settings.
3. Keep GreenAnt running and ask your AI something like "optimise my laptop for battery life".

The agent can read the computer's status, use the built-in optimiser, change modes, watt limits, battery options, lights and ready-made fan curves, and undo it all. It can't get past the safety limits, install drivers, delete files or run commands. GreenAnt sends nothing itself, but **the AI you connect will see this computer's details, and its maker may receive them.**

## Privacy and security

See [PRIVACY.md](PRIVACY.md) and [SECURITY.md](SECURITY.md). To check that only the updater can go online, run `.\check-privacy.ps1`.

## Support the project

GreenAnt is free. If it helps you, you can [donate on Ko-fi](https://ko-fi.com/straategem). The Donate button in the app opens the same page in your browser, only when you click it.

## What's next

See [BACKLOG.md](BACKLOG.md) for finished work, plans and known problems.

Found a mistake on the website, [greenant.app](https://greenant.app)? Please open an issue here.

## Contributing

Run every check with one command before you send a change. It needs Rust and Node, and tells you what it had to skip:

```
node verify.mjs
```

| Read this | For |
|---|---|
| [HANDOFF.md](HANDOFF.md) | Where things stand, how to set up, and what to do next |
| [AGENTS.md](AGENTS.md) | Rules for people and AI coding tools |
| [ARCHITECTURE.md](ARCHITECTURE.md) | How the parts fit together |
| [DECISIONS.md](DECISIONS.md) | Why things are the way they are |

Support for more laptops is the most useful thing you can add. Please open an issue with what works, and paste in the report from **My PC**, **Copy report**. It lists models and driver versions, not serial numbers or names. To add a fan model, test its table layout and restore on real hardware first. Pull requests must not add network access, admin rights to the app, or code taken from a manufacturer's software.

Made with ♥ by [Straategem](https://github.com/Straategem).

GreenAnt is an independent project, not connected to or endorsed by any laptop maker. Brand names belong to their owners. Released under the [MIT licence](LICENSE).
