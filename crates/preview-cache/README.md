# craft-preview-cache

What makes a large set of photos show up at once: moved from LightCraft's `crates/preview`
(storytold/lightcraft `746a147b`), with its tests, for every app that shows previews of raws or
other large pictures.

```toml
craft-preview-cache = { git = "https://github.com/storytold/craft-libs", rev = "<commit>" }
```

| Module | Contents |
|---|---|
| `hash` | `Hash128` and `Hasher128`: 128-bit SipHash-1-3 content hashes with a fixed key, for cache keys and duplicate detection. |
| `lru` | `Lru`: a cost-bounded least-recently-used map, and `next_tick`, the process-wide recency counter that lets one memory budget compare entries of several caches. |
| `disk` | `DiskCache`: previews as JPEG files keyed by a `Hash128`, bounded in bytes (least recently used go first), written aside and moved in, tagged as a cache folder, never touching files of other names. |
| crate root | `PreviewCache`: the memory LRU in front of a disk cache, with generations (a clear stops jobs started before it from putting pictures back) and deferred disk writes on one background thread, bounded in queued bytes. |
| `pool` | `JobPool`: worker threads with one queued job per slot (a newer one replaces it), highest priority first; jobs run inline on wasm. |

Pictures are `craft_develop::raster::Rgba8`. The cache is disposable: unreadable files are
removed and made again.
