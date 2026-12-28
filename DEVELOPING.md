# Building and changing ViceDeck

## What is missing here
The source leaves out eight files that CptnMath keeps out of CptnTrainer's own public source: `previews.bin`, `peds.txt`, `npc_display.inc`, `card.txt`, `wand.txt`, `uniquevehicle.txt`, `easyvicecityshop.txt` and `eastereggs.txt`. The finished ViceDeck carries them with CptnMath's permission. Nothing builds without them. Put your own copies in `private-data/` as `tools/build.ps1` expects. That folder is ignored by git: never commit it.

Vehicle models are not part of ViceDeck or of its licence and are not published.

## Building (PowerShell, from this folder)
You need Rust, the Visual Studio C++ tools and Python.

- `tools\build.ps1` builds `release\ViceDeck-Setup.exe`. It stops if the result names your Windows user or profile folder.
- To see the menu without the game, build the `deck_preview` example and open http://127.0.0.1:5197.
- Tests: `cargo test --manifest-path "engine/CptnTrainer-src/Trainer src/CptnTrainer-menu/Cargo.toml" --lib`, and `cargo test --release` in `installer/`.

## Where things are
- `deck/` is all of ViceDeck. `tokens.rs` has colours and sizes, `widgets.rs` every shared element, `screen.rs` the layout, `rows.rs` ViceDeck's own settings and `hud.rs` the overlay.
- `installer/` is the installer, drawn with the same shared elements.
- `engine/` is CptnTrainer 3.4.3 with small hooks, each marked `ViceDeck`.
- [ROADSTER-FX.md](ROADSTER-FX.md) and [PLAYER-DETAIL.md](PLAYER-DETAIL.md) are notes on single features.

## How each runtime loads it
- **VIctory Suspect 2.4.0:** `plugins\ViceDeck.asi`, through the bundled VISE loader. Setup reads the selected version from the launcher's settings.
- **LarpMoreBetter 0.9.1, native:** `mods\ViceDeck.dll` beside the generated `larp.exe`.
- **Tequila 0.8.1:** `mods\ViceDeck.dll`. The native check targets game version 1.0.2.1. An unsupported layout turns game actions off and writes a line to the log.
- **Vodka and classic Larp:** `mods\ViceDeck.dll`, `winmm.dll` and `version.dll`, changed together or not at all.

Suspect and native LMB read keyboard controls from `suspect.toml` or `lmb.toml`. Tequila uses the launcher's binding and data paths; `LARP_MNK_BINDINGS` and `LARP_DATA_DIR` take precedence.

## Taking over a new CptnTrainer
**Stop at 3.4.3 for the editor.** From 3.5.0 the Editor Mode is proprietary: `spooner.rs`, `spooner/`, `game/actions/editor_tools.rs`, `race.rs`, `scenes.rs`, `thumbs.rs` and the `EDITOR-RESERVED` parts of `game/actions.rs` may not be copied, changed or merged. The 3.4.3 versions here were published under the AGPL and stay under it.

For everything else: replace the allowed files in `engine/` on the branch `upstream`, commit, then `git merge upstream` on `main`. Only the marked hooks can conflict. Run the tests and build again.
