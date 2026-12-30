<img src="docs/logo.png" width="96" alt="GreenAnt logo: a green ant">

# GreenAnt Control Centre (BETA)

A free, open-source control centre for gaming laptops and PCs. Full speed when you're plugged in, and far less power use when you're not.

The app is for Windows 11. On macOS and Linux there is a command line scan so far, and a window is planned.

**Website: [greenant.app](https://greenant.app)**

GreenAnt has no accounts, no adverts and no telemetry. It contains no network code, so it collects and shares nothing about you or your PC.

> **Beta (0.2.0-beta): a work in progress, so expect rough edges.** Tested on one laptop so far: an AfterShock Rift 16X with an Intel i9-14900HX and an RTX 4090. Reports from other models are very welcome.

## What it does

- **My PC:** looks over your computer the first time you open it. It lists your main devices and lights, points out faults and old graphics drivers, and shows newer drivers that Windows Update has for your hardware. You choose what to install.
- **Live dashboard:** graphics, processor, memory and drive use, plus NVIDIA temperature, power and video memory.
- **Usage graphs:** the last five minutes of graphics, processor, memory, drive, temperature and power. They record while the window is open or one of your games is running, and are never saved.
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

## Install

You need Windows 11 and the [.NET 10 SDK](https://dotnet.microsoft.com/download). There are no ready-made downloads yet, so you build it from the source you can read here.

```powershell
git clone https://github.com/Straategem/greenant-control-centre
cd greenant-control-centre
.\install.ps1
```

It installs to `GreenAnt` in your user folder and starts with Windows. The app never asks for admin rights. To remove it, choose **Exit and restore normal settings** from its tray icon, then run `uninstall.ps1` from that folder.

In Battery Saver on battery, the screen turns off after 3 minutes and the laptop sleeps after 10.

## macOS and Linux

The part that scans a computer runs on all three systems, and GitHub tests it on each one. With the .NET 10 SDK:

```
dotnet run --project cli -c Release -- scan
```

It changes nothing. Modes, lighting, fans and the window are Windows only for now.

## Fan, laptop mode, watt limit and charge control (optional)

These need admin approval, so they are in a separate, small Windows service that you choose to add:

```powershell
.\install-fan-control.ps1
```

- **Tested models:** AfterShock Rift 16X. On anything else it refuses to change anything.
- It enforces minimum fan speeds as temperatures rise, and always runs at 100% at the top.
- Changing the laptop's mode also loads your laptop maker's own fan curve for that mode. This needs the maker's app installed.
- Watt limits can only go below the maker's own limit for each mode, never above it.
- The laptop runs the curve itself, so the fans still respond to heat if GreenAnt or Windows stops.
- Turning it off, stopping the service or running `uninstall-fan-control.ps1` puts your laptop's own curve back.

Fan control changes how your laptop cools itself. Use it at your own risk and keep an eye on temperatures.

## Privacy and security

See [PRIVACY.md](PRIVACY.md) and [SECURITY.md](SECURITY.md). To check for network code yourself, run `.\check-privacy.ps1`.

## Support the project

GreenAnt is free. If it helps you, you can [donate on Ko-fi](https://ko-fi.com/straategem). The Donate button in the app opens the same page in your browser, only when you click it.

## What's next

See [BACKLOG.md](BACKLOG.md) for finished work, plans and known problems.

Found a mistake on the website, [greenant.app](https://greenant.app)? Please open an issue here.

## Contributing

Run the checks before you send a change: `dotnet run --project tests -c Release`, `dotnet run --project tests-core -c Release` and `.\check-privacy.ps1`.

Support for more laptops is the most useful thing you can add. Please open an issue with what works, and paste in the report from **My PC**, **Copy report**. It lists models and driver versions, not serial numbers or names. To add a fan model, test its table layout and restore on real hardware first. Pull requests must not add network access, admin rights to the app, or code taken from a manufacturer's software.

Lovingly made by [Straategem](https://github.com/Straategem).

GreenAnt is an independent project, not connected to or endorsed by any laptop maker. Brand names belong to their owners. Released under the [MIT licence](LICENSE).
