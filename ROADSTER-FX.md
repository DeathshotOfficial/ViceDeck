# Roadster rocket effects and frame timing

This is the configuration the driver liked on 28 December 2026. The combined trainer source is at `2982914`, the four-pipe preset at `bf54027`. The performance changes are in `8a9f019` and `483d492`. Keep the body editor when building from this branch.

## Reproduce the look

Back up the existing file, then copy [the preset](presets/roadster.fire.txt) to `%LOCALAPPDATA%\ViceDeck\aircraft\roadster.fire.txt`. Both Vodka and Tequila use this file. The DLL reads it on entering the Roadster and checks its modification time every 64 script ticks. Release boost between edits. Setup embeds the trainer DLL, so distribute the preset separately when moving to a new machine.

- Each of the four rear pipes gets nitrous at 2.4, a narrow afterburner at 0.10 and white vapor at 0.85. Keep `trail none` explicit. Omitting a group restores its default. A single 0.38 afterburner on the center trail looked like one large aircraft engine.
- Each active stunt nozzle gets nitrous at 2.8, an afterburner at 0.21 and vapor at 1.15. Keep the lift and landing smoke at 0.75 and the flame rings at 1.1. The glow comes from the individual effects. No global bloom change is needed.
- Use `weap_muz_fire_extinguisher` directed `along` the first axis for the vapor and the flame effects directed `back` along the negative second axis. The shorter name `weap_extinguisher` failed to load. Missile and rocket trails alone were accepted but gave no convincing smoke on this car.
- Each non-comment line gives the group, effect name, size and axis. The parser accepts up to three lines per group. Full boost and four-corner lift each request 20 effects. A two-jet flip requests six. Idle requests zero.

## Port the approach to another vehicle

1. Measure the nozzle centers and directions in vehicle-local coordinates. See `MAIN`, `CORNERS`, `blows` and `Fire::plan` in [car_game.rs](deck/car_game.rs). Keep thrust and the set of firing nozzles driven by physics. Give each layer and nozzle its own stable key scoped to the vehicle.
2. Attach each effect once. Let the engine carry it between script ticks. Reuse scratch buffers, update flicker size, and change throttle only when thrust changes. Clear cached entries on reload, vehicle change, or burn end. Reacquire after gaps.
3. See `Live::update` and [Kept](deck/aircraft_car.rs). Check the key, slot and generation. Resolve the handle again on the script thread before touching the effect. Never retain an effect pointer across frames. The vehicle callback keeps valid notes alive for at most 250 ms after the last script update.
4. Reuse alone still stalled. Repeated process-memory writes for tiny per-jet updates were expensive here. [roadster_fx.cpp](deck/roadster_fx.cpp) uses guarded in-process stores for the request flag, size and transform. The menu crate's build.rs compiles it. Prefer a supported engine API where available. The offsets, signatures, pool layout and ABI here are build-specific. Verify them independently before porting. Keep the runtime compatibility checks and fallback.

## Verify a change

Run the menu crate tests with `cargo test --manifest-path "engine/CptnTrainer-src/Trainer src/CptnTrainer-menu/Cargo.toml" --lib`. Build with `tools\build.ps1`. Close the game before replacing DLLs. Back up installed binaries separately from Git. Tequila loads `mods\ViceDeck.dll`. On this Vodka installation the same DLL also goes to `winmm.dll` and `version.dll`. Keep local builds and private data on this PC.

Compare a cruise, sustained boost, jump, flip and landing in the same area. Match timestamps in `%LOCALAPPDATA%\ViceDeck\ViceDeck.log` to the runner's frame times in `logs\launcher.log` or `logs\tequila-native.log`. Check for missing effects, reuse counts and peak script FX milliseconds. Script steps, real rendered FPS and generated frames are different measurements. Check a screenshot too. An accepted effect can be invisible.

In the first Tequila test reuse alone peaked at 283.55 ms. Earlier Vodka runs showed roughly 94–161 ms. With guarded stores, Vodka measured 1.26 ms on the first sustained boost and about 0.1 ms on subsequent stunts. The final four-pipe preset measured about 0.16–0.23 ms on repeated burns after warmup. These are script costs on this machine, not GPU timings. The final live measurements were on Vodka.

## Separate Roadster wheel experiment

Motion blur was already off. The driver saw very few blocky wheel artifacts with frame generation off in Vodka, and similar artifacts at 2× and 4×. Tequila 0.7.2 also lists wheel flicker in generated frames in its changelog. This implicates interpolation. The cause of the remaining shimmer is unknown.

The first experiment (`a08e9bd`) chose the nearest equivalent spoke in a sixfold pattern. The driver reported that the shape held up but rotation looked frozen even at modest speeds. A 60° step can look identical to zero movement. Avoid folding the measured angle back onto the nearest spoke.

The next version uses signed longitudinal velocity in [car_game.rs](deck/car_game.rs). In [aircraft_car.rs](deck/aircraft_car.rs), `Ride::roll` advances two continuous angles once per script tick. The shell radii are 0.3264 m front and 0.3604 m rear. At walking pace the angle follows distance divided by radius. Faster motion eases toward 330° per second with a maximum of 23° per tick, below half a spoke interval. Verify the tick and render rates when porting. Multiple ticks per picture can still produce aliasing.

`rolling_wheel` takes the axle direction and position from the donor and applies the visual angle after steering and camber. This only affects the driven Roadster's visible wheels. Physics is unchanged. Visual speed is deliberately compressed at speed and travel cannot reproduce independent tire slip, locked wheels or free spin in the air.

Compare a steady crawl, acceleration, coast, stop and reverse from the side at fixed frame generation. Add `spokes 0` on its own line to `%LOCALAPPDATA%\ViceDeck\aircraft\roadster.tune.txt` for original donor motion. Use `spokes 1` or remove that line for continuous visual rotation. Preserve any other lines. The trainer checks for changes while driving. Watch the spokes, tire lettering, pavement and front arch separately. A change to the rim alone cannot fix interpolation across the whole scene.
