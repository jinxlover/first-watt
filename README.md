# First Watt

Build a hydro power station from first principles, in your browser. **[Play the demo](https://jinxlover.github.io/first-watt/)**

A workshop in an untouched valley needs power. Gather wood, clay and iron ore, craft the parts, drive an excavator to turn the stream, and assemble a machine that makes enough electricity.

- Water that really flows through whatever you dig, dam or tip
- Power worked out from real formulas: flow, drop, speed, friction and heat
- A panel on every machine showing where its power is being lost
- Two jobs: 2 kW from a water wheel, then 10 kW from a piped turbine

You need a mouse, a keyboard and a current desktop browser. A playthrough takes about 15 minutes. There is no saving yet.

## Controls

| Key | Action |
|---|---|
| W A S D | Walk or drive |
| Mouse | Look, or swing the excavator's arm |
| Left click | Gather, place a part, or dig |
| Right click | Take a part off, or tip the bucket |
| Shift, Space | Run, jump |
| E | Use a workbench or furnace, drive, climb out |
| 1 to 9 | Pick a part, or make one at a workbench or furnace |
| Shift + 1 to 9 | Break a part down at a workbench or furnace |
| R | Turn a wheel or turbine before placing it |
| Q | Put a part away |
| M | Sound on or off |
| Esc | Free the mouse |

## How real is it?

The water uses the local-inertia form of the shallow water equations, a method made for flood modelling (Bates, Horritt and Fewtrell, 2010). Pipe friction uses the Darcy-Weisbach equation, and cable loss is current squared times resistance. Some things are simplified: wheel, turbine, gear and generator efficiencies are fixed typical values, and a wheel keeps a steady speed.

## Build it yourself

You need Rust with the `wasm32-unknown-unknown` target, Node.js and PowerShell.

    ./build.ps1
    cargo test --release -p sim

The build packs everything into `index.html`, which opens straight from disk. The rules and physics are in `sim`, the drawing and controls in `game`, and the page, on-screen text and sound in `web`.

Made with [macroquad](https://github.com/not-fl3/macroquad) (MIT or Apache 2.0), whose script is in `web/mq_js_bundle.js`.
