# Feature checklists

Machine state for the section 100% loop. One file per `docs/sections.json` id:

```
docs/re/<id>.features.json
```

## Schema

```json
{
  "id": "appearance",
  "home": { "theme": "light" },
  "features": [
    {
      "id": "theme",
      "label": "Appearance Light / Dark / Auto",
      "kind": "enum",
      "sources": ["loctable:Theme", "ax", "searchTerms:Appearance"],
      "store": "NSGlobalDomain AppleInterfaceStyle",
      "state": "verified",
      "home": "light",
      "notes": ""
    }
  ]
}
```

`kind`: `toggle` | `enum` | `slider` | `gallery` | `sheet` | `nav` | `read` | `engine`.

`state`: `identified` → `trapped` → `crate` → `slint` → `verified`.

`pct` in `sections.json` is `verified / features.length` (engine/read features count). Close the GitHub issue only when every feature is `verified`.

Remaining waves after Foundation / Appearance / Wallpaper / General hub: [`QUEUE.md`](./QUEUE.md). Catalog-only until that wave is in the crate.


Help blurbs, accessibility warning sheets, and Cancel buttons are not features unless they persist a store.
