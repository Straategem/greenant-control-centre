# Backlog

What's done, what's next and what's stuck. Tested on one laptop so far: an AfterShock Rift 16X.

## Next
- A window for macOS and Linux. The scan already runs there; modes, sensors and lighting need their own code for each system.
- Moving more of the Windows app into the shared core.
- Lights on Linux, using the ones the kernel already offers.
- SSD wear and temperature. Windows only gives these to admins, so it would need the optional service.
- Ready-made downloads, so nobody needs the .NET SDK. They should be signed first.

## Needs a real check
- The app on a desktop PC, and on laptops with AMD graphics. The wording and rules are tested, but not on real hardware.
- The scan on a real Mac and a real Linux gaming PC. GitHub's test machines are virtual.
- The laptop service connecting by itself after a real restart (it used to give up if the fan controller was slow to start).
- Graphs that keep recording while a real game runs.
- Heat warnings on a laptop that is really overheating.
- Game profiles with a wide range of games, especially ones that start through a launcher.
- The performance button in each mode, with watt limits set.

## Parked
- **Memory, motherboard and graphics card lights, and USB devices without Dynamic Lighting.** Every maker has its own method, and some need admin rights. OpenRGB covers many, but its licence doesn't allow its code here, so it would have to be a link to a copy you run yourself.
- **Installing drivers itself.** That needs admin rights and downloads, which GreenAnt avoids on purpose.
- **Switching graphics mode from GreenAnt.** The setting isn't documented, and a wrong value could leave a black screen. It needs a before-and-after comparison on a real laptop. Until then the Battery tab checks for the two things that have gone wrong: a second Windows install and a missing Intel driver.
- **Fans and watt limits on other models.** Each one needs testing on real hardware before it's allowed.
- **Windows key lock while playing.** GreenAnt would have to watch every key you press, which breaks its privacy promise and may upset anti-cheat software. Many gaming keyboards have their own switch for it.
- **In-game overlay.** Anti-cheat software can object to overlays, so it needs a design that never touches the game.
- **Graphics card power limits.** On laptops NVIDIA usually locks these.

## Done in 0.2.0-beta
- My PC: a first look over any computer, with driver advice and a list of devices that may have lights.
- A shared core and command line scan for Windows, macOS and Linux.
- Desktop PCs without a battery, and AMD built-in graphics.
- Four modes, automatic Battery Saver, watt limits, custom fan curves and the performance button with its light.
- Battery health, charge care, battery report and the list of programs keeping NVIDIA awake.
- RGB lighting with a colour picker, device pictures and lighting profiles.
- Game profiles, heat warnings, startup apps, drive health and mode shortcuts.
- Your own list of apps for Battery Saver to slow down.
- Lights that follow the mode, battery or temperature, and settings backup and restore.
- Usage graphs, and the programs using the most processor.
- Automated tests, a local error log and a size limit on the history file.
