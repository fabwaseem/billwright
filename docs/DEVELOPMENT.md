# Development

You need Node 22.12 or newer, pnpm, Rust 1.90 or newer and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). `scripts/notices.py` and some checks need Python 3.

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

Set `BILLWRIGHT_DATA_DIR` to a folder of its own while you work, so that your real books are never touched. In debug builds this also replaces file dialogs with answers from `desk.json` in that folder. The tests use this.

## Checks

| Check                        | Command                                                      | Systems |
| ---------------------------- | ------------------------------------------------------------ | ------- |
| Licence notices              | `node scripts/check-headers.mjs`                             | all     |
| Types, format, lint          | `pnpm typecheck`, `pnpm lint`                                | all     |
| Unit tests                   | `pnpm test`                                                  | all     |
| Rust, in `src-tauri`         | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` | all |
| The real app                 | `cargo build` in `src-tauri`, then `pnpm e2e`                | Windows |
| Pictures of every screen     | set `GALLERY=1`, then `pnpm e2e all`                         | Windows |
| Known problems in crates     | `python scripts/check-crates.py` (asks osv.dev)              | all     |

`cargo build` in `src-tauri` needs a `dist` folder, so run `pnpm build` once before it. The app tests drive WebView2 over its debugging port 9338, which is why they run on Windows only. Vite uses port 1438. The pictures go to `.fixtures/gallery`.

`cargo test` writes `src/lib/bindings.ts` again when a command changes. Commit it.

## Official validators

These need Java and are not part of the normal checks. The test tools go to `.fixtures/`, which git ignores.

1. `sh scripts/fetch-official-cases.sh` gets the test cases that CEN and KoSIT publish. `cargo test` then compares the built-in checker with them.
2. Put these into `.fixtures/validators`: the [KoSIT validator](https://github.com/itplr-kosit/validator) 1.6.3 as `kosit/validator.jar`, its [XRechnung configuration](https://github.com/itplr-kosit/validator-configuration-xrechnung) as `config/`, and the [Mustang command line tool](https://github.com/ZUGFeRD/mustangproject) 2.27.0 as `mustang/mustang.jar`.
3. `bash scripts/validate-official.sh` checks what `cargo test` wrote. `python scripts/validate-broken.py` makes sure that broken files are refused.

Run them whenever you touch `core/einvoice` or `core/pdf`, and update [COMPLIANCE.md](COMPLIANCE.md).

## Sample and test data

Names are invented. Tax numbers and banks are made up so that they cannot belong to anyone: German VAT IDs start with `DE9990000`, bank codes with `99999999`. A few tests use IBANs that are printed everywhere as examples, such as `DE89 3704 0044 0532 0130 00`. Please keep it that way.

## Pinned versions

`specta`, `tauri-specta` and `specta-typescript` are fixed exactly. They are release candidates that work together, and the 1.x line does not support Tauri 2.
