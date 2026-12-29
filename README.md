# GreenAnt Control Centre

A free, open-source control centre for Windows gaming laptops. Full speed when you're plugged in, and far less power use when you're not.

GreenAnt has no accounts, no adverts and no telemetry. It contains no network code, so nothing about you or your PC is collected or shared.

> **Early version (0.1).** Tested on one laptop so far: an AfterShock Rift 16X with an Intel i9-14900HX and an RTX 4090. Reports from other models are very welcome.

## What it does

- **Live dashboard:** graphics, processor, memory and drive use, plus NVIDIA temperature, power and video memory.
- **Four modes:** Battery Saver, Quiet, Balanced and Performance.
- **Automatic battery saving:** when you unplug, it turns off processor turbo, favours efficient cores, drops the laptop screen to 60 Hz, lowers brightness and slows background apps. Your own settings come back when you plug in, even after a crash.
- **Battery monitor:** power draw in watts and time left, based on what your laptop is really using.
- **Graphics check:** warns you when the NVIDIA chip can't sleep, a common cause of poor battery life.
- **RGB lighting:** colour and brightness for any keyboard, mouse or laptop that supports Windows Dynamic Lighting.
- **Performance button:** follows the button on some Uniwill/Tongfang-built laptops (sold by AfterShock, XMG, Eluktronics and others) when the maker's software is installed.

## What it can't do yet

- **Fan curves, power limits, and built-in lights that don't support Dynamic Lighting.** These are different on every brand. Keep your maker's app installed for them.
- **Swap graphics chips instantly.** On most laptops that is a firmware setting that needs a restart. With hybrid graphics turned on, Windows can let the NVIDIA chip sleep by itself.
- **Temperature and power for AMD or Intel graphics.** Usage still works.

## Install

You need Windows 11 and the [.NET 10 SDK](https://dotnet.microsoft.com/download). There are no ready-made downloads yet, so you build it from the source you can read here.

```powershell
git clone https://github.com/Straategem/greenant-control-centre
cd greenant-control-centre
.\install.ps1
```

It installs to `GreenAnt` in your user folder and starts with Windows. It never asks for admin rights. To remove it, choose **Exit and restore normal settings** from its tray icon, then run `uninstall.ps1` from that folder.

In Battery Saver on battery, the screen turns off after 3 minutes and the laptop sleeps after 10.

## Privacy and security

See [PRIVACY.md](PRIVACY.md) and [SECURITY.md](SECURITY.md). To check for network code yourself, run `.\check-privacy.ps1`.

## Contributing

Support for more laptops is the most useful thing you can add. Please open an issue with your model and what works. Pull requests must not add network access, admin rights, or code taken from a manufacturer's software.

GreenAnt is an independent project, not connected to or endorsed by any laptop maker. Brand names belong to their owners. Released under the [MIT licence](LICENSE).
