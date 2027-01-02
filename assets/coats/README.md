# Coats

What lies thinly on a surface: limewash, tar, rust, soot, moss. [The plan](../../docs/specs/COATS.md). `<name>.coat.json` describes one. No coat has code of its own.

```json
{ "about": "Lime and water, brushed on and gone where rain and hands get at it",
  "color": [0.82, 0.79, 0.7], "roughness": 0.9, "metal": 0, "hides": 0.9, "levels": 0.2,
  "patchy": 0.5, "size": 0.25, "soft": 0.3,
  "where": { "all": 0.9, "edges": -0.7, "foot": -0.5, "high": 0.4 } }
```

| Key | Meaning | From, to |
|---|---|---|
| `about` | In words | |
| `color` | Red, green and blue, as light is counted, not as screens store it | 0 to 1 |
| `roughness`, `metal` | 0 is a mirror, 1 is dull; 1 is bare metal | 0 to 1 |
| `hides` | How much of what is below it covers where it lies | above 0, to 1 |
| `levels` | How much it evens out the bumps below | 0 to 1 |
| `patchy` | How uneven it lies, and `size`, how wide its patches are in metres | 0 to 1, 0.01 to 10 |
| `soft` | How wide its border is: near 0 is paint, 1 is soot | 0.02 to 1 |
| `where` | Where it lies, added up. All may be left out and are 0 then: `all`; `edges` that stand free; `joints`; `foot`, the lowest `high` metres (0.5 unless told) above the lowest place of the thing; `runs` of water down upright sides; `up` and `down`, sides that look up or down | -2 to 2, `high` 0.05 to 10 |

It lies where the sum is over 0.5, with a border of `soft`. At least one of `where` must be above 0, or it lies nowhere and is refused.

**Use them** in a `.build.json`, on the model or on an entry of `pieces`, whose own list counts instead of the model's:

```json
"coats": ["tar", { "coat": "moss", "amount": 0.6 }, { "coat": "soot", "on": "tar" }]
```

- **Order:** each lies on those before it. At most four.
- **`amount`** is 0 to 1, and 1 unless told. It is taken off the sum: 0.6 leaves the places where that is over 0.9. 0 is the same as not being in the list.
- **`on`:** lies only where that coat lies, which must come before it in the list. Where tar goes, its soot goes.
- **A coat twice in a list is refused,** and so is an unknown one, with the names that there are.
