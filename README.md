<div align="center">

# ViceDeck

**An in-game trainer with a menu that is quick to read and easy to use.**

Mouse, keyboard, Xbox and DualSense. Single player only.

[**Download the beta**](https://github.com/DeathshotOfficial/ViceDeck/releases)

<img src="screenshots/menu.png" alt="The ViceDeck menu open on the Player page" width="900">

</div>

> [!NOTE]
> **ViceDeck is in beta.** It's normal to run into some bugs. If something doesn't work for you, [report it](https://github.com/DeathshotOfficial/ViceDeck/issues) and we'll try to fix it. Say which setup you use, what you did and what happened, and attach `%LOCALAPPDATA%\ViceDeck\ViceDeck.log` if you can (look through it first, it can show your Windows user name).
> Back up your save before you start, as with any mod.

## Supported runners

| Runner | Version | |
| :--- | :--- | :--- |
| Vodka | 0.9.2 | Tested |
| Tequila | 0.7.2 | Tested |
| LarpMoreBetter (LMB) | 0.9.1 | Supported. Tell us how it runs for you |
| VIctory Suspect | 2.4.0 | Supported. Tell us how it runs for you |

## What it does

- **A real menu.** Search everything with `Ctrl+F`, star favourites, type exact amounts such as `250k` or `1.5m`, move and resize the window.
- **Remembers your options.** They come back the next time you play. Money, wanted level and chaos toys never do, and an option the game crashed right after stays off.
- **Your own keys and buttons.** Separate presets for walking, cars, bikes, boats and aircraft. Remapping pauses in menus, shops, the map and the phone.
- **Plug, an app on the in-game phone.** Buy a car from your in-game bank account, have it driven to you, or sell it again. Your save is copied before the first purchase of a session.
- **Aim assist and flight displays.** Adjustable aim assist, a jet and a gunship display, and missiles that follow the aircraft they are locked on to.
- **Autopilot.** Follows your GPS route in a careful, fast or rushed style. Hold brake to take over.
- **Emotes.** Browse and search them, or pick one from a wheel.
- **Resource overlay.** Frame rate, processor, graphics card and memory, plus a speedometer around the minimap.

<img src="screenshots/keys.png" alt="Changing controller buttons in ViceDeck" width="900">

<img src="screenshots/overlay.png" alt="Resource overlay settings in ViceDeck" width="900">

## Loading it

1. Close the game.
2. Download `ViceDeck-Setup.exe` from [Releases](https://github.com/DeathshotOfficial/ViceDeck/releases), open it, choose your runner's folder (for example your Vodka folder, not the game's own files) and press **Install**. If it replaces another trainer, it keeps a backup and can put it back.
3. Start the game with mods turned on, then open the menu.

| Your runner | Choose this folder | Opens with |
| :--- | :--- | :--- |
| Vodka, classic Larp | The one with `vodka.exe` or `larp.exe` | `F4` or `Insert` |
| Tequila | The one with `tequila.exe` | `F4` or `Insert` |
| LarpMoreBetter (native) | The one with the generated `larp.exe`; finish Native Setup first and keep Clean Session off | `Ctrl+M` |
| VIctory Suspect | The one with the launcher; keep Suspect Menu enabled and run Setup again after changing versions | `Ctrl+M` |

On a controller, use `RB + A` or `R1 + Cross`.

ViceDeck is not code-signed, so Windows may warn you before it opens. To remove it, open Setup again.

## Controls

| | Keyboard and mouse | Xbox | DualSense |
| :--- | :--- | :--- | :--- |
| Select | Click or `Enter` | `A` | `Cross` |
| Back | Right-click or `Backspace` | `B` | `Circle` |
| Favourite | Middle-click or `H` | `Y` | `Triangle` |
| Emote wheel | `Z` | `RB + B` | `R1 + Circle` |
| Key helper | `F9` | `RB + View` | `R1 + Create` |

Settings, save copies and your original key bindings are in `%LOCALAPPDATA%\ViceDeck`.

## Not included

No game files, no game, and no help getting it. ViceDeck's own vehicle models are not published.

ViceDeck is an unofficial fan project. It is not affiliated with, endorsed by or supported by Rockstar Games or Take-Two Interactive.

## Credits and licence

ViceDeck is built on **[CptnTrainer](https://github.com/CptnMathh/CptnTrainer) by CptnMath**, version 3.4.3, changed since December 2026. The features that reach into the game come from that project, and some of its data files are included in the finished ViceDeck with CptnMath's permission.

It also builds on:

- **VODKA** by skuza-oss (GPL-3.0-or-later): telling what the player rides and which button does what.
- [OpenSix](https://github.com/mybugga/OpenSix) (GPL-3.0): adding aircraft.
- [Kerosene](https://github.com/ACDevkit/Kerosene) (MIT): the GPS route and driving styles.
- [VISE](https://github.com/letilav0/VISE) (MIT), [phone-kit](https://github.com/dazacode/phone-kit) (MIT or Apache-2.0), vise-trailer and [Palmshift](https://github.com/Piixell/Palmshift): the phone app.
- [VI-Emotes](https://github.com/skicarver522/VI-Emotes) (MIT), [Save Garage](https://github.com/NotHGM/save-garage) and [Astra XO](https://github.com/jazzbuzz/astraxo-gta6-save-editor) (GPL-3.0): emotes and vehicle data, through CptnTrainer.

ViceDeck's own parts are Copyright (C) 2026 DeathshotOfficial. The whole is free software under the [GNU AGPL v3 with CptnTrainer's additional terms](LICENSE), without any warranty. Notices for other projects are in [deck/THIRD-PARTY.md](deck/THIRD-PARTY.md). To build or change it, see [DEVELOPING.md](DEVELOPING.md).
