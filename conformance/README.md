# Conformance

PHP is the oracle. The pinned Composer project in `php/` runs every case in `cases/` through
`dragonmantank/cron-expression` v3.6.1 and writes the self-contained fixture files under `fixtures/`.

```text
conformance/
├── cases/       inputs, one case per call or scenario, each with a stable id
├── php/         the Composer project that pins dragonmantank/cron-expression v3.6.1
├── fixtures/    PHP's output, generated and committed, with provenance and manifest.json
└── generate.sh  the regeneration command named in parity.toml
```

## Fixture format and count rule

Each file in `fixtures/` (`parse.json`, `schedule.json`, `dst.json`, `aliases.json`) is self-contained:
every entry under `cases` carries its stable `id`, `fn`, input parameters, and PHP's `out` object.
Every returned timestamp is recorded as `{ "rfc3339", "timestamp", "timezone" }` so ports in any
language can assert exact instants, offsets, and IANA timezone names without reading `cases/`.

The fixture `count` in `parity.toml` equals `total_cases` in `fixtures/manifest.json`: the sum of
all entries across every `cases` array in `fixtures/*.json`.

## Regenerating and checking

Regenerate in the pinned image (`[environment] image` in `parity.toml`), then compare:

```sh
scripts/kit parity regenerate
scripts/kit parity check
```

Never edit files in `fixtures/` by hand.
