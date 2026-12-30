# Backlog

What's done, what's next and what's stuck. Tested on one laptop so far: an AfterShock Rift 16X.

## Next
- Keep recording the graphs while a game runs, so you can look back afterwards.
- Show which programs use the most processor, since that drains the battery too.
- SSD wear and temperature. Windows only gives these to admins, so it would need the optional service.
- Reactive lighting: colours that follow the mode, temperature or battery level.
- A Windows key lock while playing.
- Back up and restore all settings to a file.
- Ready-made downloads, so nobody needs the .NET SDK. They should be signed first.

## Needs a real check
- The laptop service connecting by itself after a real restart (it used to give up if the fan controller was slow to start).
- Heat warnings on a laptop that is really overheating.
- Game profiles with a wide range of games, especially ones that start through a launcher.
- The performance button in each mode, with watt limits set.

## Parked
- **Switching graphics mode from GreenAnt.** The setting isn't documented, and a wrong value could leave a black screen. It needs a before-and-after comparison on a real laptop. Until then the Battery tab checks for the two things that have gone wrong: a second Windows install and a missing Intel driver.
- **Fans and watt limits on other models.** Each one needs testing on real hardware before it's allowed.
- **In-game overlay.** Anti-cheat software can object to overlays, so it needs a design that never touches the game.
- **Graphics card power limits.** On laptops NVIDIA usually locks these.

## Done in 0.2.0-beta
- Four modes, automatic Battery Saver, watt limits, custom fan curves and the performance button with its light.
- Battery health, charge care, battery report and the list of programs keeping NVIDIA awake.
- RGB lighting with a colour picker, device pictures and lighting profiles.
- Game profiles, heat warnings, startup apps, drive health and mode shortcuts.
- Your own list of apps for Battery Saver to slow down.
- Usage graphs.
- Automated tests, a local error log and a size limit on the history file.
