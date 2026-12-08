# Wick bench: design

Written 2026-12-07 from a design conversation with the owner. **Status: approved by the owner on 2026-12-08.**

**Corrections found while planning (2026-12-08):**
- **D3 compared two different motors as if they were one.** The 3.5–5 V figure is the MC400 kit's motor (SZDoit listing); 3.3–5 V is Yahboom's own MD520 motor. So D3 is now two builds, one per motor.
  - "Trust a source" is tested instead on the Anker A1340's 12 V current: 3 A on anker.com against 1.5 A on Anker Japan. That is one product with two disagreeing pages.
- **The driver's 3.3 V encoder supply is not on Yahboom's pages** (checked 12-08). It is marked estimated until the board arrives on Dec 17.
- **The kit motor's 3.5–5 V** comes from listing text read earlier. The listing could not be read on 12-08, so it is marked estimated until confirmed on the owner's order page.

The bench will be its own project. Its folder (`~/Downloads/Dev/wick-bench`, working name) is made only after approval, so this document lives beside Wick's question map (`questions.md`) for now and moves into the new project as its first file.

## Why

The owner's words: "build a clone. We want to add our own components, connections, and check the requirements like connections, power, wire and circuits."

Wick's kit-first build (26 Nov – 7 Dec) hit surprises that a bench would have shown before any part was bought:

1. The board would not boot from the bank through a USB-C-to-barrel adapter.
2. One USB-C port was shared by the screen, the hub and the Wi-Fi stick.
3. The motor encoders are rated 3.5–5 V, but the driver's encoder header gives 3.3 V.
4. Four motors stalling draw about 10–12 A, against a 3 A USB-C port.
5. The motor voltage plan moved three times (20 V, then 9 V, then 12 V).

The owner's method is now: map the parts, learn them, check how they fit, design, and only then buy (`questions.md`). The bench is where that checking happens, and where owned parts can be practised with before they are wired for real.

It is also a learning project (STANDARD a3). It teaches circuits over time, chip emulation, physics, and how separate engines run in step with each other.

Online labs were looked at first (iynk.tech, robotics-lab.si, Faber; see `questions.md`). None holds Wick's parts. None checks USB-C power negotiation, wire loss and heat, or a native program talking to the simulated parts. The bench is an original build: nothing of iynk's look, names or layout is copied.

## Decided by the owner (2026-12-07)

- A **full simulator**, not a rule checker alone. Parts behave over time.
- The **first version has all three layers**: electrical, code and body. Body includes driving in a room and flying.
- It is **its own project**, not inside dry. The owner was told this breaks the 12-05 one-project rule and chose it.
- **Approaches** (below): B, its own Rust project.

## Goals (first version)

1. **Parts are data.** Each part is a folder with a self-describing file. Adding a part that fits an existing kind of behaviour needs no code.
2. **Build by connecting.** Place parts, join them with connectors, cables and wires.
3. **Check before running.** Static checks in the four families the owner named: connections, power, wire, circuits.
4. **Run over time.** Electrical, code and body run in step on one clock.
5. **Watch and break.**
   - Meters and scope traces on any pin or wire.
   - Problems listed as they happen.
   - Faults switched on during a run (unplug, short, stall, drop a pack, cut the serial link).
6. **Talk to a real program.** A program on the Mac, written in any language, talks to a simulated part through a serial port the bench creates.
7. **Every number says where it came from.** Each number is one of:
   - verified (with its URL);
   - measured (with date and meter);
   - derived (with the sum);
   - estimated (with the reason).
8. **Wick's parts ship with it.** The first library holds the parts Wick owns or is considering (list below), plus the basic parts needed to join them.
9. **Headless too.** A command-line `check` and `run` print their results, so anyone can check "done" by running a command.

## Done means (a stranger can check by running)

Each scenario is a saved build plus a scenario file in the project's `examples/` folder.

| # | Scenario | Command | Passes when |
|---|---|---|---|
| D1 | VENTUNO Q fed 5 V only over USB-C | `wick-bench check examples/boot-5v` | A power problem says the board needs 9–20 V PD and 5 V alone faults (Arduino user manual) |
| D2 | Screen, hub and Wi-Fi stick on the board's one USB-C port | `wick-bench check examples/one-port` | A connections problem names the port conflict, and a power problem shows the port's budget |
| D3 | The MC400 kit's motor encoder (listed 3.5–5 V) on the driver's 3.3 V encoder supply; then Yahboom's own MD520 motor (3.3–5 V) on the same supply | `wick-bench check examples/encoder-level` and `wick-bench check examples/encoder-level-md520` | The first gives a connections problem naming both voltages, each with its source and fidelity. The second passes (corrected 12-08, see below) |
| D4 | Four JGB37-class motors stall together on one 12 V PD contract | `wick-bench run examples/four-stall scenarios/stall.toml` | The scope shows the current rise; the bank's limit trips (marked estimated); the problem list names the time and the current |
| D5 | The same drive at 9 V, 12 V and 20 V | `wick-bench run … --sweep motor_volts=9,12,20` | One table: wheel speed, peak current and checks per voltage |
| D6 | A test program on the Mac drives the robot over the simulated serial port | `wick-bench run examples/wick-drive scenarios/drive-2m.toml` plus `examples/brain/drive.py` connected to the printed port | The robot covers 2 m in the room; encoder counts stream back in the driver's published format |
| D7 | Reference quad hovers, then flies at 1 m/s | `wick-bench run examples/ref-quad scenarios/hover.toml` | Electrical power drawn from the pack at 1 m/s is within 15% of the published 124.6 W (Duawlfin, Table II), and the pack sags over the flight. The motor and prop numbers come from their makers' data, never from the paper, so this is a real prediction (see "Calls made") |
| D8 | The same builds in the window | open the app, load each example, press Check and Run | Same problems and traces as the command line |

**Checked against the real thing** (owner rule, 12-05): at least one bench prediction is compared with a meter reading on an owned part, and the gap is written into that part's data.

The candidate is no-load and stall current of one JGB37 motor on the Yahboom driver at 12 V, measured with the KM003C. It must be done before the MC400 kit goes back (by 2027-01-31). The owner picks which reading.

## Non-goals (first version)

- **Running in a browser or on a phone.** The chip emulator and the serial ports need a program on the Mac, and a browser page can't create a serial port (MDN). A browser view of a running bench can come later.
- **VENTUNO's own microcontroller** (STM32H5), as firmware or as a message model. No open emulator exists for that chip (checked: Renode, QEMU and the others). No first-version scenario needs it, and Wick hasn't decided whether that chip will drive the motors (`questions.md`, S3 and "Board and driver"). Its header pins stay in the board's data, so level and pin checks still cover them. A model of its Bridge (the MessagePack-RPC link to Linux) is parked until Wick picks that path.
- **Every PWM pulse over long runs.** Simulating each pulse at 20 kHz is too slow for minutes of driving. Motors use averaged models; a short window can be re-run in full detail.
- **A 3D view.** The physics is 3D underneath. The window shows a top view and a side view.
- Cameras, vision, sound, Wi-Fi networks.
- Heat inside boards. Only wires and connectors heat up in the first version.
- Exporting schematics, circuit boards or printable parts.
- Agent (MCP) tools. Every action is a named event (below), so a tool layer can be added later without a redesign.
- Mecanum wheels. That kit is going back and conflicts with the no-noise rule (P6). The first body kinds are differential drive, four-wheel skid steer, and the reference quad.

## Anti-goals (it fails even if it works)

- A number shown without its source. That makes a guess look exact.
- The bench says "fine" and the real part fails, and the bench's data stays as it was. When measured and modelled disagree, the part's data is corrected.
- Code the owner can't follow (STANDARD purpose).
- "Done" without output from a run.
- Scope creep: the first version is this document. New ideas go to a parked list, not into code.

## Constraints

- **Rust**, edition 2024.
- **GPUI** for the window, with the same pins as dry: `gpui-pre` 0.3.12, `gpui-pre-platform` 0.3.12, `gpui-component` 0.10.0. The owner's dry knowledge carries over.
- **The owner's code standard** (`~/Downloads/Dev/leetcode-export/STANDARD.md`) applies in full:
  - One named place for app state: plain structs, `Debug + Clone + Serialize`.
  - Every change goes through `apply(state, event) -> state`, so a run replays exactly.
  - Guard clauses and short functions.
  - Tests are written with the behaviour.
  - Never kill the app; fail visibly.
  - Vertical slices.
  - No new framework without a reason the owner agrees to.
- **Module routine** (STANDARD, agreed 12-02): Explain → Draw → Confirm → Build → Read back.
  - It applies to the core modules: parts and the build, checks, the clock and scheduler, and each engine adapter.
  - Leaves (part data files, example builds) are built more simply (STANDARD rule 8).
- **Self-describing objects**: information lives in the data (each field says what it means); code holds structure only.
- **Every download or install needs the owner's OK first**, with file name, source and size. That covers `libngspice`, Renode, Yahboom's firmware hex, and any compiler toolchain.
- Anything that listens on a port binds to 127.0.0.1 only.
- Commits only when the owner asks.
- Machine: the owner's M4 Max Mac on macOS 27.

## Approaches considered

| | Approach | Trade-off | Outcome |
|---|---|---|---|
| A | Inside dry: simulator core next to dry's core, drawn by dry | Keeps the one-project rule; moves at dry's small-cycle pace | Not picked |
| **B** | **Its own Rust project, same engines and design** | **Moves faster; a second project** | **Picked by the owner, 12-07** |
| C | TypeScript in the browser on CircuitJS (has motor and battery parts) | Still needs a Mac helper for chips and serial; its GPL licence spreads to the whole app; leaves Rust | Not picked |

Dropped before the choice:
- **Forking Faber.** Its circuit solver handles steady states only, its physics is a flat rover with no flight, its CI is failing, and it has one author.
- **The 2026 pure-Rust circuit solvers.** All are under 1,000 downloads.
- **Xyce.** GPL, and its step-by-step link with outside programs is marked as still under development.

## The design

### Engines (all open source, joined, not rewritten)

| Layer | Engine | How it's joined | Checked 12-07 |
|---|---|---|---|
| Electrical | **ngspice** shared library (`libngspice`) | Our own Rust bindings to its C header `sharedspice.h` (about 500 lines; the only crate, `ngspice-sys`, dates from 2021). Each step, ngspice asks us for the values of outside sources and gets the time with it, so it runs in step with the other engines | ngspice 47, 2026-08-11, Modified BSD; Homebrew has it bottled (`ngspice` stable 47, with `libngspice` listed as a dependency) |
| Chips | **Renode** 1.17.1 | Its External Control API: run for a set time, set and read GPIO, react to GPIO changes, set ADC values. UARTs appear as pseudo-terminals | MIT, macOS arm64 build; `stm32f103.repl` has 5 USARTs, timers with PWM and encoder mode, GPIO, I2C |
| Body | **Rapier** 3D (`rapier3d` crate) | Called directly from Rust | 0.36.1, Apache-2.0 |
| Serial | Pseudo-terminal pairs (`serialport` crate, `TTYPort::pair()`) | A program on the Mac opens the path the bench prints | `serialport` 4.10.1 |

Equations no engine provides are written in Rust. Each one cites its source in a comment:
- **Mecanum rollers:** later, not in the first version.
- **Rotor thrust and drag torque:** thrust = k_T·ω² and drag torque = k_Q·ω², with a first-order motor lag (the RotorPy and Gazebo multicopter models, MIT and Apache-2.0).
- **USB-C PD negotiation.**
- **The power bank's limit and trip behaviour.**

### Crates

`wick-bench` is a Cargo workspace. The engine crates are kept apart so the core never depends on one.

| Crate | Holds | Depends on |
|---|---|---|
| `bench-core` | Part and build types, checks, the run state, the event log, the clock and scheduler, and engine *ports* (traits). Touches no disk, network, screen or engine | nothing outside std, serde, toml |
| `bench-models` | Behaviour written in Rust: PD sources and sinks, the bank, converters, averaged DC motor, BLDC+ESC, rotor, Yahboom protocol | `bench-core` |
| `bench-spice` | ngspice adapter | `bench-core`, `libngspice` |
| `bench-renode` | Renode adapter | `bench-core`, Renode |
| `bench-body` | Rapier adapter: room, bodies, wheels, rotors | `bench-core`, `rapier3d` |
| `bench-serial` | Pseudo-terminal adapter | `bench-core`, `serialport` |
| `bench-cli` | `wick-bench check` and `wick-bench run` | all of the above |
| `bench-app` | The GPUI window | all of the above |

In Java terms, an engine port is an interface in the core. Each adapter crate is an implementation, and only the app and the CLI choose which implementations to plug in. Tests can plug in a fake engine.

### Parts (data)

A part is a folder: `part.toml`, plus an optional picture. A field may carry a `why` line. Every number has a value, a unit and a source:

```toml
id = "jgb37-520-12v-30"
name = "JGB37-520 gearmotor, 12 V, 1:30, Hall encoder"
kind = "motor-dc-brushed"   # which behaviour model runs it

[numbers.stall_current]
value = 3.0
unit = "A"
fidelity = "verified"        # verified | measured | derived | estimated
source = "https://www.yahboom.net/study/Quad-MD-Module/13991"

[numbers.winding_resistance]
value = 4.0
unit = "ohm"
fidelity = "derived"
source = "12 V / 3.0 A stall"
note = "No seller publishes it; sellers range 2.4–3 A stall, so 4–10 ohm"

[[pins]]
name = "M+"
type = "motor-terminal"

[[pins]]
name = "ENC_VCC"
type = "power-in"
volts = { min = 3.3, max = 5.0 }
# A second source with different limits sits in [[numbers.alternatives]]
```

**When sources disagree,** the part keeps every source.
- By default, the checks use the worst case.
- A build may name the source it trusts for a part: in `build.toml`, `trust = "<source id>"` on that part.
- Either way, every problem or note says which source was used and names the ones that disagree.

Known cases today:
- Anker 12 V at 3 A (anker.com) against 1.5 A (Anker Japan).
- Encoder supply 3.5–5 V against 3.3–5 V.
- Yahboom's MD520 table, which contradicts itself.

**Pin types:**
- power-in, power-out, ground;
- logic, with its level;
- uart, i2c;
- usb-c, with its data role, power role and PD offers or requests;
- encoder, motor-terminal, battery-terminal;
- shaft (mechanical).

**Behaviour kinds in the first version.** A part that fits none of these needs a new kind, written in Rust; that is code, by design.

| Kind | Examples |
|---|---|
| `pd-source` | Anker A1340, RAPID Pro X |
| `battery-pack` | 3S LiPo for flight |
| `converter` | buck, boost, PD trigger lead, iFlight PD100W adapter |
| `link` | USB-C cable, barrel lead, screw terminal, JST lead, wire of a given gauge and length |
| `protection` | fuse, switch |
| `board-linux` | VENTUNO Q: power-sink profile, ports, serial endpoints, header pins with their levels |
| `device-by-protocol` | Yahboom 4-ch driver |
| `mcu-emulated` | a Renode platform plus a firmware file |
| `motor-dc-brushed` | JGB37-520 |
| `motor-bldc-esc` | A2212 1400 kV class with ESC |
| `prop` | 8-inch |
| `body` | frame mass, wheel size and track, or arm length |

**First library:**
- **Brain:** VENTUNO Q.
- **Packs:** Anker A1340; RAPID Pro X (owned until returned); a 3S 2200 mAh LiPo (reference quad).
- **Driver:** Yahboom 4-channel motor driver.
- **Motors and wheels:** JGB37-520 12 V 1:30; 97 mm wheel; 67 mm wheel.
- **Flight:** A2212 1400 kV with ESC; 8-inch prop; iFlight PD100W adapter.
- **Converters:** 12 V PD trigger lead; USB-C-to-barrel lead.
- **Links:** USB-C cables (3 A, 5 A); wires 18, 20, 22 and 24 AWG; a fuse.
- **Other boards and devices:** the espresso screen; the USB hub; the 4 TB NVMe in its USB case.

### The build (data)

A build is a folder holding:
- `build.toml`: the parts placed and the connections between pins, each through a link part;
- `room.toml`: walls, boxes and floor friction (the owner's room, editable);
- `scenarios/*.toml`: timed actions and faults;
- `results/`: what each run wrote.

Everything is plain text, so a build can be read, diffed and shared.

### Checks (static, before a run)

Each check has:
- an id and its family;
- a severity: problem, warning or note;
- a message in plain words;
- the numbers it used, with their sources.

| Family | First-version checks |
|---|---|
| Connections | Pin types fit (power to power, TX to RX); logic levels within each side's limits; plug fits socket; port count (two things on one port); a USB-C port used for both power and data by different parts; buses shared by too many devices |
| Power | Each sink's needs against what its source offers; the PD contract each pair agrees (or fails to); per-port and whole-source budgets at typical and peak load; run time from usable energy (with the measured usable-Wh figures where they exist) |
| Wire | Current against gauge rating; voltage drop at peak current; temperature rise at steady current |
| Circuits | Shorts, reverse polarity, back-feed between sources, a missing ground, current at stall and at start-up against each source's limit |

### Running (over time)

**One clock.** The base step is 1 ms:
- the body engine steps;
- the circuit engine advances one step with averaged motor models;
- the chip engine runs for the same 1 ms;
- the protocol models handle any bytes that arrived.

**Two-way coupling:**
1. The circuit gives each motor its current.
2. Current × torque constant × gearing drives the wheel or rotor in the body engine.
3. The wheel or rotor speed comes back as the motor's speed.
4. That speed sets the back-voltage in the circuit on the next step.

**Pace:**
- With a program on the Mac connected, the bench runs at real time (1×), because that program can't be paused.
- Headless, with no outside program, it runs as fast as it can.
- The window shows the pace and any lag.

**Detail window.** The user picks a short span, say 50 ms. The bench re-runs it from the recorded state with every PWM pulse in ngspice, to show ripple and start-up spikes.

**Checks during a run:**
- over-current held longer than a source's trip time or a fuse's curve;
- voltage below a part's brown-out level;
- wire temperature over its rating;
- a pack below its cut-off.

**Faults** are events in the scenario, or added from the window during a run:
- unplug a link;
- short two pins;
- stall a wheel;
- remove a pack;
- cut the serial link.

**Record and replay.** Every run writes its event log and sampled signals. Replaying the log lands on the same state (STANDARD rule 4).

**What "state you can see" covers** (my call, see "Calls made"):
- ngspice, Renode and Rapier keep their own insides, like a library or a database does.
- The bench's state holds, at every 1 ms step:
  - every value passed between engines (motor currents and speeds, pin levels, bytes);
  - every value the engines report (node voltages, wire currents, body positions);
  - the event log.
- A dump at any moment shows all of that.
- A replay re-runs the engines from the event log.
- Bytes from a program on the Mac are logged with the step they arrived on. A replay reproduces that run without the program; running the program again makes a new run.
- "Same state" means bit-identical on the same Mac with the same engine versions. Rapier's determinism option is on.

The detail window starts ngspice from the recorded node voltages and motor currents at that moment (SPICE initial conditions).

### Code layer

- **The brain program** runs on the Mac as a normal program in any language.
  - The bench creates a pseudo-terminal for each serial endpoint, prints its path, and puts a fixed link to it in the build folder (`build/ports/yahboom`).
  - The program opens that path at 115200 baud, as it would open the driver's real USB serial port.
  - The window also has a console for typing commands by hand.
- **The Yahboom driver** is a protocol model written from Yahboom's published commands (study page 13989):
  - settings: `$mtype:`, `$deadzone:`, `$mline:`, `$mphase:`, `$wdiameter:`, `$MPID:`, `$flash_reset#`;
  - driving: `$spd:` (closed loop) and `$pwm:` (range −3600 to 3600);
  - reading back: `$upload:` streaming `$MAll:`, `$MTEP:` and `$MSPD:`; `$read_vol#`;
  - I2C at 0x26.

  Its speed control follows the published behaviour: a 100 Hz loop and incremental PID, from the community rebuild, marked estimated.
- **Yahboom's real firmware in Renode** is a short trial inside the first version.
  - With the owner's OK to download `FourWay_Motor_STM32.hex`, run it on Renode's `stm32f103` and connect its UART to a pseudo-terminal.
  - Go: it answers `$read_vol#`. The bench then offers both the model and the real firmware.
  - No-go: the finding is written down and the model stays.
- **VENTUNO's microcontroller** is not simulated in the first version (see Non-goals). When Wick picks that path:
  - its Bridge becomes a message model (MessagePack-RPC between Linux and the STM32H5, Arduino `Arduino_RouterBridge` / `arduino-router`);
  - real firmware on it waits for an STM32H5 emulator.
- **Flight control** for the reference quad is a simple controller built into the bench (attitude and altitude). It answers thrust, weight, battery sag and flight time.
  - Real flight-controller firmware (PX4 or ArduPilot software-in-the-loop) comes when Wick's fly body has a flight controller chosen; none is chosen yet (`questions.md`, Body controller).

### Body layer

- **Room:** from `room.toml`. Floor, walls and boxes as fixed bodies, with floor friction set per material.
- **Drive bodies:** differential drive and four-wheel skid steer. Each wheel is a rigid body on a joint with friction against the floor, and mass comes from the parts placed on the body. JGB37 motors with 97 mm wheels are the first drive set.
- **Reference quad:** the published Duawlfin numbers (arXiv 2505.13836): about 800 g, four A2212 1400 kV motors on 8-inch props, a 3S 2200 mAh pack.
  - Thrust and torque come from rotor speed. Rotor speed comes from the ESC's averaged electrical model. Pack voltage limits the maximum thrust.
  - It exists to check the flight maths against published figures (D7) before Wick's own fly body is designed.
- **Views:** a top view (the room, the robot, its path) and a side view (height), plus traces.

### The window

```
┌ Build ▾   Check   ▶ Run 1×   ❚❚   Step   Faults ▾   ● Record ─────────────┐
│ Parts        │ bench                                      │ Inspector     │
│ [search    ] │                                            │ USB-C cable   │
│ Power        │  [Anker A1340]──USB-C 12 V──[PD trigger]   │ 1.0 m, 3 A    │
│ Boards       │                               │            │ drop 0.18 V ✓ │
│ Drivers      │  [VENTUNO Q]──USB──[Yahboom 4-ch]          │ source: …     │
│ Motors       │                      ║ M1 M2 M3 M4         │ fidelity:     │
│ Links        │                   [JGB37] ×4               │   derived     │
├──────────────┴────────────────────────────────────────────┴───────────────┤
│ Checks (3) │ Scope │ Serial: ports/yahboom │ Body: top / side │ Run log   │
└───────────────────────────────────────────────────────────────────────────┘
```

- Parts are blocks with their pins named.
- A wire is drawn by dragging from one pin to another, then choosing the link part.
- Selecting anything shows its numbers and sources in the inspector.
- The look is the bench's own; nothing is taken from iynk.

### Order of building (each step ends with a run that shows it working)

1. **Core and static checks on Wick's parts, command line only.** D1, D2 and D3 pass.
2. **Circuit engine, averaged motors, the PD bank model.** D4 and D5 pass.
3. **Real-part check:** one meter reading against the bench, and the part data corrected. It comes this early because the MC400 kit goes back by 2027-01-31.
4. **The window:** see and edit a build; checks, scope and inspector. D8 for D1–D5.
5. **Body:** the room and a drive body, with two-way motor coupling.
6. **Code:** pseudo-terminals and the Yahboom protocol model. D6 passes.
7. **Renode trial** with Yahboom's hex: go or no-go, written down.
8. **Flight:** the reference quad. D7 passes. D8 complete.

### Known risks

- **ngspice bindings are ours to write**, and long runs with many motors may be slow. Measure the step time in step 2 before building on it.
- **Renode's External Control API from Rust, in-process, on macOS arm64** is untested by us. Step 7 is the trial; steps 1–6 don't depend on it.
- **The brain program must accept a path like `/dev/ttys012`.** macOS port lists don't show pseudo-terminals.
- **Data that doesn't exist, so it's estimated:**
  - motor winding resistance;
  - the bank's trip point and restart time;
  - which PD contract the VENTUNO Q asks for;
  - power bank internal resistance.

  Each is marked in the part's data, with a scenario ready to re-run once measured.
- **GPUI draws 2D only.** The body views are drawn from the physics state as 2D shapes.

## Left to the builder

- Crate and module names beyond those above.
- Step-size tuning beyond the 1 ms base.
- Exact TOML layouts.
- The plotting widget.
- Default check thresholds, each with its source.
- Test layout.
- How the window lays out its panes.

## Calls made in writing (the owner checks these)

1. **State you can see, with outside engines.** The engines' insides are treated like a library's. The visible state is everything that crosses between engines plus everything they report, every step. Making the engines' insides part of the dump would rule out ngspice, which can't save and reload a run partway through.
2. **Disagreeing sources.** Worst case by default; a build may name the source it trusts. Every message names both.
3. **D7 is a real prediction.**
   - The motor and prop numbers come from makers' data, not from the Duawlfin paper.
   - "Flying power" means electrical power from the pack. The builder first checks how the paper measured it.
   - The model is never tuned to match the paper. If it misses by more than 15%, the miss is reported with the input traced as its cause, and the owner decides.
4. **VENTUNO's microcontroller is out of the first version.** No scenario needs it, and Wick hasn't chosen that path. It is parked.
5. **The real-part check moves to step 3,** before the MC400 kit goes back.
6. **Engine downloads are asked for in batches,** at the start of the step that needs them.

## Answered by the owner after the builder check (2026-12-08)

1. **Module routine: this document is the Explain step.**
   - For each core module, Claude draws it (the state it holds, and how one change flows through), and the owner confirms the drawing before any code.
   - After the build, the owner reads back its worked example.
   - Part data, example builds and research go ahead while a module waits on the owner.
2. **The bench is the one project until its first version passes D1–D8 and the real-part check.**
   - dry is parked as it is, on its branch (`dev/glass`, uncommitted work left untouched).
   - Every session works the bench.
