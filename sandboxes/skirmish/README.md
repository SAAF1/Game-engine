# skirmish
Ships that fight until one side gives up. The rules of the battle live here and in the files of [`battles/`](./battles), never in `crates/`.

**Before you change how a captain decides, or what a hit does:** read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.

```
cargo run --release -p skirmish -- sandboxes/skirmish/battles/two_ships.battle.ron --out scenarios/fought.scenario.ron
```

It prints how the fight goes and writes it as an ordinary scenario, with every order as an event. So `cargo xtask shot`, the window and the Mac loop can all show it without knowing about battles. The cameras `beside`, `above`, `from side 0` and `from side 1` follow the fight. Keep the file in `scenarios/`, since it names its models from there. It needs the detailed ship: `npm run detailed-ship --prefix tools/cooker`.

- **It is rules** for [`eng-rules`](../../crates/eng-rules/README.md): `Ruled` asks `Battle` before each step, records and saves. `prepare` first writes the arranged scene, and beside it a `*.game.ron` that names it and the battle. That is the file to load. A battle with loose water aboard can't be saved yet.
- **A battle** (`*.battle.ron`) names a scene, a sea, the rules, and who starts where on which side.
- **The rules** (`*.rules.ron`) hold every number: guns, aim, range, how many hits a ship takes, what each hit costs her.
- **A captain** looks at a `View` and answers with a `Wish`: a way to go, how much sail, whom to shoot at. `Plain` is a simple one. `Battle<C>` takes any other, such as a player. Whatever a captain remembers is saved.
- **Guns** fire one by one, when each bears on the target and no friend is in the way. The gunner's error is random, but the same `seed` gives the same battle.
- **A hit** is what physics says it is: the ball met the hull. It throws dust, may end the gun beside it, and slows the ship. After `strength` hits she stops, falls silent and smokes.

Not there yet: holes that let water in, falling masts, hurt people, sinking. Balls still go through sails, masts and people, because only the hull has a shape. The push of the sails doesn't depend on the wind.
