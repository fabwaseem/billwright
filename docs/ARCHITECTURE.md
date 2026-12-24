# Architecture

Billwright is a [Tauri 2](https://v2.tauri.app/) app. Rust does all the work with files, money and rules. React draws the window.

```text
src/                 the window (React, TypeScript, Tailwind)
  features/          one folder for each screen
  components/ui/     buttons, lists, fields, dialogs
  lib/bindings.ts    generated from Rust, never edited by hand
  lib/platform.ts    what differs between Windows, Linux and macOS
src-tauri/src/
  core/              rules without files or database
    money, doc, derive      decimal amounts and totals
    einvoice/               EN 16931 model, UBL and CII writers and readers, checks
    pdf/                    page layout, PDF/A-3 with embedded XML
    bank/                   CAMT, MT940, CSV readers and the matching
    vat, receipt, people    VAT boxes, receipt text, client import
  db/                SQLite: numbers, locks, logbook, month end, backup
  commands/          the only functions the window can call
  desk.rs            dialogs, opening files and links, behind one trait
  ocr.rs             text of photos (Windows only)
  snap.rs            snap layouts for the drawn title bar (Windows only)
```

## Decisions

- **Money is decimal, and only Rust calculates it.** The window sends and shows decimal strings. VAT is calculated once for each rate and category, as EN 16931 asks.
- **What you see is what is locked.** Saves of a draft run one after the other. Issuing waits for the last one, and the dialog shows the total from the database.
- **Issued means locked in the database.** Triggers refuse changes even if the program has a mistake. Each entry of the logbook contains the hash of the one before.
- **A match needs reasons.** Matching collects facts (amount, number, name, account, date) and calls a match sure only if two independent ones agree. There is no score.
- **The window has no file access.** Commands do whole jobs. Dialogs run on the Rust side and return a result, not a path to play with.
- **PDF pages and pictures** reach the window through the private `bw:` protocol, which serves nothing else.
- **Two sets of books:** `own` and `sample`, each with its own database and files.

## Systems

| Part           | Windows                                      | Linux                               | macOS                               |
| -------------- | -------------------------------------------- | ----------------------------------- | ----------------------------------- |
| Window buttons | Drawn by the app, with Windows' snap layouts | From the desktop                    | From macOS, inside the title bar    |
| Shortcuts      | Ctrl                                         | Ctrl                                | Cmd                                 |
| Photo text     | `Windows.Media.Ocr`                          | Not yet, the app says so            | Not yet, the app says so            |
| Start failure  | Message window                               | Terminal                            | System log                          |

`tauri.linux.conf.json` and `tauri.macos.conf.json` hold what differs in the window and the packages.

More about the look is in [DESIGN.md](DESIGN.md), about the standards in [COMPLIANCE.md](COMPLIANCE.md).
