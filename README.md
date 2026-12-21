# RimTune

A free Windows app for setting up Thrustmaster racing wheels: rotation angle, force feedback strength, auto-center, per-game profiles and a live view of the wheel and pedals. It is a native app written in Rust.

This is an unofficial community project. It is not made or endorsed by Thrustmaster.

![Before: the Thrustmaster Control Panel. After: RimTune](docs/cover.png)

## Download and run

1. Install the official [Thrustmaster driver](https://support.thrustmaster.com) for your wheel if you have not already. The wheel needs it to leave its start-up mode.
2. Open the [Releases page](https://github.com/Imustyk/rimtune/releases) and download `rimtune-windows.zip`.
3. Right-click the zip, choose **Extract All**, and open the new folder.
4. Plug in the wheel, switch it on, and let it finish calibrating. On a T300, set the switch on the base to **PC / PS3**.
5. Run `rimtune.exe`. There is nothing to install.

Windows may show "Windows protected your PC" because the app is not code-signed. Choose **More info**, then **Run anyway**, only if you downloaded it from this repository.

If the Releases page is empty, [build it yourself](#build-from-source).

## First use

1. Check that the top right corner says your wheel is connected.
2. Open **Pedals** and press each pedal. Its bar should rise from 0%.
3. Open **Test** and start at the lowest strength. Hold the rim lightly and keep fingers clear of the spokes.
4. Open **Profiles** and apply the profile for your game, or create one.

Changes go to the wheel immediately and save by themselves. Close other wheel software, including the Thrustmaster Control Panel, while you change settings, because the last program to write a setting wins.

## What it does

### Overview

![Overview page](docs/screenshots/overview.png)

The active profile, connection status, firmware version, live input and the most used settings on one page.

*Screenshots in this section use Simulated input, so no wheel is connected in them.*

### Wheel & FFB

![Wheel and force feedback page](docs/screenshots/wheel.png)

| Control | What it changes |
| --- | --- |
| Rotation angle | Lock-to-lock steering range, from 270° to the wheel's limit |
| Force feedback strength | Overall motor force |
| Auto-center | The wheel's own centering spring, on or off, with strength |
| Damper and Spring | Extra resistance and centering. Applied only while **Hold spring & damper** is on |
| Deadzone and Sensitivity | The on-screen steering display only. Games are not affected |

The page also shows live steering, buttons and the D-pad.

If a game feels heavy or dull around the center, turn Auto-center off and let the game control centering.

### Test

![Test page](docs/screenshots/test.png)

A button for every force the app can send:

| Test | What you should feel |
| --- | --- |
| Pull left, Pull right | A steady pull |
| Ramp left, Ramp right | A pull that grows |
| Sine, Square, Triangle | Side to side, from smooth to sharp |
| Sawtooth up, Sawtooth down | Builds then drops, or hits then fades |
| Rumble | Fast vibration |
| Spring | Turn the rim: it pulls to the center |
| Damper | Turn the rim: it feels heavier |

Strength is capped at 60% and every test stops by itself. Answer **Yes** or **No** after each test. **Run all tests** goes through the list and waits for your answer each time. Auto-center also pulls the wheel to the middle, so turn it off if you want to feel Spring and Damper clearly.

The lower half checks every button, the D-pad, the pedals and the steering. Anything that works turns green. **Copy results** puts everything on the clipboard for a bug report.

**Motor temperature** is not shown, because no documented USB command reads it. The page explains the signs of a hot motor instead.

### Tray icon

RimTune stays next to the clock when you close its window, and reapplies your profile if you unplug and reconnect the wheel. Click the icon to open the window. Right-click it and choose **Quit** to exit. Windows may hide the icon behind the **^** arrow; drag it onto the taskbar to keep it visible. You can turn this off in Settings.

### Pedals

![Pedals page](docs/screenshots/pedals.png)

Live throttle, brake and clutch travel, with the raw values. This page only displays data; it does not calibrate pedals.

### Profiles

![Profiles page](docs/screenshots/profiles.png)

Six starter profiles. Create, edit, duplicate, delete, and switch from any page with the menu at the top.

### Settings

![Settings page](docs/screenshots/settings.png)

- Five accent colors and reduced motion
- Simulated input, to try the app without a wheel
- Automatic connection at launch
- Keep running in the tray when closed
- Export and import of all profiles as one file
- Device details you can copy into a bug report

## Supported wheels

![Supported wheels page](docs/screenshots/wheels.png)

| Wheel | USB ID (044f:) | Support |
| --- | --- | --- |
| T300 RS, T300 RS GT, T300 Ferrari | b66e, b66f, b66d | Full control, up to 1080° |
| T248, T128 | b696 | Full control, up to 900° (untested) |
| TX | b669 | Full control, up to 900° (untested) |
| TS-XW | b692 | Full control, up to 1080° (untested) |
| TS-PC Racer | b689 | Full control, up to 1080° (untested) |
| T598, T818, T-GT III | | Not controlled: no documented protocol found |
| T150, TMX, T500 RS | | Recognised, not controlled: different protocol |
| T80, Ferrari 458 Spider | | Not controlled: no force feedback motor |

A T-GT II can appear as a T300, and an Xbox T598 in Legacy mode appears as a TS-XW. The app then treats them as those models.

"Untested" means the wheel uses the same documented protocol as the T300, but nobody has confirmed it with this app. The app never sends commands to wheels marked "Not controlled".

### Test status

| Check | Result |
| --- | --- |
| T300 RS detected, live input report read | Confirmed on a real wheel |
| T300 RS accepts rotation, strength, auto-center and the first force commands | Confirmed on a real wheel |
| T300 RS force tests, pedals, D-pad and buttons | Confirmed on a real wheel |
| All other wheels | Not tested |

## How it works

The app talks to the wheel directly over USB HID. A background thread looks for a known wheel, sends the active profile, and reads steering, pedals and buttons. When you move a slider, only the changed setting is sent. If the cable is unplugged, the app searches again and reapplies the profile when the wheel returns.

Force tests are played through DirectInput, the same way games use the wheel. The Thrustmaster driver only drives the motors for a program that uses DirectInput, so this works without the official control panel open. RimTune takes the wheel only for the length of a test and then gives it back, so games can use it.

The wheel commands follow the GPL-licensed Linux driver [hid-tmff2](https://github.com/Kimplul/hid-tmff2).

Settings are stored in `%APPDATA%\RimTune\state.json`. The app does not update firmware and does not send any data over the internet.

## Troubleshooting

| Problem | Try this |
| --- | --- |
| "No wheel found" | Check power and USB, then reconnect the cable |
| "Start-up mode" message | Install the official driver, then reconnect the cable |
| Force tests do nothing | Close any game that is using the wheel, then try again. Install the official Thrustmaster driver if it is missing |
| Pedals stay at 0% | Press each pedal fully, then check the pedal cable at the base |
| Settings do not stay in a game | Set the same rotation in the game, and close other wheel software |
| Something else | Run `rimtune.exe --probe` in a terminal and attach the output to an issue. It moves the wheel with light forces |

## Build from source

You need [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/Imustyk/rimtune
cd rimtune
cargo run --release
```

`cargo test` runs the tests. `cargo run -- --probe` checks a connected wheel.

## License

Copyright (C) 2026 Igor Musteata and contributors.

Licensed under the [GNU General Public License v3.0 or later](LICENSE), without any warranty. You may use, change and share it; if you distribute a modified version, you must provide its source under the same license.

The bundled Inter font uses the [SIL Open Font License](assets/fonts/Inter-LICENSE.txt). Thrustmaster and its product names are trademarks of their owners.
