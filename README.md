# Thrustmaster Hub

A free Windows app for setting up Thrustmaster racing wheels: rotation angle, force feedback strength, auto-center, per-game profiles and a live view of the wheel and pedals. It is a native app written in Rust.

This is an unofficial community project. It is not made or endorsed by Thrustmaster.

![Overview page](docs/screenshots/overview.png)

*All screenshots use Simulated input, so no wheel is connected in them.*

## Download and run

1. Install the official [Thrustmaster driver](https://support.thrustmaster.com) for your wheel if you have not already. The wheel needs it to leave its start-up mode.
2. Open the [Releases page](https://github.com/Imustyk/UI_Updated_Thrustmaster_app/releases) and download `thrustmaster-hub-windows.zip`.
3. Right-click the zip, choose **Extract All**, and open the new folder.
4. Plug in the wheel, switch it on, and let it finish calibrating. On a T300, set the switch on the base to **PC / PS3**.
5. Run `thrustmaster-hub.exe`. There is nothing to install.

Windows may show "Windows protected your PC" because the app is not code-signed. Choose **More info**, then **Run anyway**, only if you downloaded it from this repository.

If the Releases page is empty, [build it yourself](#build-from-source).

## First use

1. Check that the top right corner says your wheel is connected.
2. Open **Pedals** and press each pedal. Its bar should rise from 0%.
3. Open **Wheel & FFB**, choose **Test FFB**, and start at the lowest strength. Keep your hands clear of the rim.
4. Open **Profiles** and apply the profile for your game, or create one.

Changes go to the wheel immediately and save by themselves. Close other wheel software, including the Thrustmaster Control Panel, while you change settings, because the last program to write a setting wins.

## What it does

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

### Force feedback test

![Force feedback test](docs/screenshots/test.png)

Pull left, pull right, rumble or spring. Strength is capped at 60% and every test stops by itself.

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
| T300 RS rotation command accepted | Confirmed on a real wheel |
| T300 RS force tests, spring, damper, pedals | Built to the documented protocol, not yet confirmed on a real wheel |
| All other wheels | Not tested |

## How it works

The app talks to the wheel directly over USB HID. A background thread looks for a known wheel, sends the active profile, and reads steering, pedals and buttons. When you move a slider, only the changed setting is sent. If the cable is unplugged, the app searches again and reapplies the profile when the wheel returns.

The wheel commands follow the GPL-licensed Linux driver [hid-tmff2](https://github.com/Kimplul/hid-tmff2).

Settings are stored in `%APPDATA%\ThrustmasterHub\state.json`. The app does not update firmware and does not send any data over the internet.

## Troubleshooting

| Problem | Try this |
| --- | --- |
| "No wheel found" | Check power and USB, then reconnect the cable |
| "Start-up mode" message | Install the official driver, then reconnect the cable |
| Pedals stay at 0% | Press each pedal fully, then check the pedal cable at the base |
| Settings do not stay in a game | Set the same rotation in the game, and close other wheel software |
| Something else | Run `thrustmaster-hub.exe --probe` in a terminal and attach the output to an issue. It moves the wheel with light forces |

## Build from source

You need [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/Imustyk/UI_Updated_Thrustmaster_app
cd UI_Updated_Thrustmaster_app
cargo run --release
```

`cargo test` runs the tests. `cargo run -- --probe` checks a connected wheel.

## License

Copyright (C) 2026 Igor Musteata and contributors.

Licensed under the [GNU General Public License v3.0 or later](LICENSE), without any warranty. You may use, change and share it; if you distribute a modified version, you must provide its source under the same license.

The bundled Inter font uses the [SIL Open Font License](assets/fonts/Inter-LICENSE.txt). Thrustmaster and its product names are trademarks of their owners.
