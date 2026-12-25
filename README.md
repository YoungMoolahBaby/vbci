# VBCI

The Via Balaena Culinary Institute. At its peak, a farm/greenhouse/hydroponic/aeroponic
farm-to-table vegan/vegetarian app, and "a very data engineering oriented app" (Jon, 2026-10-11).
How it is built, the rules that keep it honest, and the plan: `docs/architecture.md`.

This is a fork of via-balaena/vbci, and where the work is done since 2026-12-24. Commits are signed
and history is linear. Every change must pass the Quality Gate
(`.github/workflows/quality-gate.yml`): formatting, clippy, and the tests, including the repo's own
checks in `crates/repo`. The warehouse's tests read USDA's data and Wikidata's from a cache: fill it
once with `cargo run -p balaena-warehouse -- fetch` (into `$VBCI_CACHE`, else
`$XDG_CACHE_HOME/vbci`, else `~/.cache/vbci`), which downloads the zips and Wikidata revisions
`sources.toml` pins and refuses any whose sha256 differs.

## Use

`vbci`, the command line, takes its data only from the export, which is built into it:

```
cargo run -p vbci -- analyze recipes/red-lentil-soup.cook
cargo run -p vbci -- search red lentil
cargo run -p vbci -- info
```

`cargo install --path crates/vbci --locked` puts it on the path, as `vbci analyze` and so on, with the
export as it is then: install it again for a newer one.

`analyze` prints a recipe's report, as `docs/recipes/` holds VBCI's own; `search` finds
ingredients and USDA foods by name, for writing an ingredient's aliases and forms; `info` says what
the export came from.

## License

The code and its documentation are licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

The project's own data records, in the paths [DATA-LICENSE.md](DATA-LICENSE.md) lists, are
dedicated to the public domain under CC0 1.0 Universal ([LICENSE-CC0](LICENSE-CC0)).
So is the export, `export/datapackage.json`, generated from them, USDA's data and Wikidata's.
