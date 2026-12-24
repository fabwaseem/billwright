<p align="center">
  <img src="assets/logo.png" alt="" width="112">
</p>

<h1 align="center">Billwright</h1>

<p align="center">Write invoices and EU e-invoices, match them to your bank statements and prepare the German VAT return, all on your own computer.</p>

<p align="center">
  <a href="https://github.com/fabwaseem/billwright/actions/workflows/ci.yml"><img src="https://github.com/fabwaseem/billwright/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/fabwaseem/billwright/releases"><img src="https://img.shields.io/github/v/release/fabwaseem/billwright?include_prereleases&label=release" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-AGPL--3.0--only-6B1E28" alt="Licence: AGPL-3.0-only"></a>
</p>

![The bank screen: each movement with the invoice or receipt it belongs to, and the reasons beside it](docs/screenshots/bank.png)

> **Billwright is not tax advice.** It is not certified by anyone and sends nothing to a tax office. It calculates with what you enter and choose. Ask a tax adviser when you are unsure, and compare the numbers before you file them.

## Why it exists

Free tools write an e-invoice and leave the rest to you: who has paid, which receipt is missing, what goes into the VAT return. Programs that do the rest usually want your bank login and keep your books on their servers.

Billwright does the whole month on your computer. You download the statement from your bank and drop it on the window together with your receipts. There is no account, no upload and no telemetry.

## What it does

**Month end.** What is still missing, and the German VAT return (USt-Voranmeldung) box by box with the documents behind each number. You type or copy the numbers into ELSTER yourself. One button puts everything for your tax adviser into a zip.

![Month end: what is missing on the left, the VAT return by box on the right](docs/screenshots/month-end.png)

**Invoices, written on the page itself.** Quotes, deposits, credit notes, recurring invoices, several VAT rates, reverse charge, small business rules and other currencies. Documents come in English, German or French. Issued invoices are locked and numbered without gaps.

![Writing an invoice directly on the page](docs/screenshots/invoice.png)

**E-invoices.** It writes XRechnung (UBL and CII) and ZUGFeRD / Factur-X (EN 16931 profile, PDF/A-3b). It opens the ones you receive and explains what is wrong with them in plain words. An invoice of yours that came back can be written again properly.

![The checks beside an invoice that is not ready to be issued](docs/screenshots/checks.png)

**Receipts.** Drop PDFs, photos or whole folders. Billwright reads shop, date and amounts on your computer and finds the bank movement that paid them.

![A receipt beside the fields that were read from it](docs/screenshots/receipt.png)

It reads bank statements as CAMT, MT940 or CSV and explains every match. It imports clients from CSV or vCard, and exports to CSV and to a DATEV-style batch. A chained logbook shows changes made behind the app's back.

What was checked against official validators, and which rules were not, is written down in [docs/COMPLIANCE.md](docs/COMPLIANCE.md).

## Download

This is version 0.1.0, the first release. Nobody outside the project has tried it yet. Every file is on the [releases page](https://github.com/fabwaseem/billwright/releases).

| System  | File                                                                                 | Needs                     |
| ------- | ------------------------------------------------------------------------------------ | ------------------------- |
| Windows | `Billwright_0.1.0_x64-setup.exe`                                                     | Windows 10 or 11, 64-bit  |
| Linux   | `Billwright_0.1.0_amd64.AppImage`, `.deb` or `.rpm`                                  | x86-64 with WebKitGTK 4.1 |
| macOS   | `Billwright_0.1.0_aarch64.dmg` (Apple silicon) or `Billwright_0.1.0_x64.dmg` (Intel) | macOS 13.3 or newer       |

Linux and macOS files were built and started by a machine only, and are left out of a release when their build fails.

The files are **not signed**, so Windows and macOS show a warning. [docs/INSTALL.md](docs/INSTALL.md) explains what to press and how to check your download.

## First steps

1. Open Billwright and press **Look around with sample books**. The studio, its clients and all numbers in it are invented.
2. Open **Bank**, choose a movement and read why Billwright thinks it fits. Press **Book it**.
3. Open **Month end** to see what is missing and the boxes of the VAT return.
4. Press **Go to mine** at the top, fill in your letterhead and write the first invoice.
5. Make a backup now and then under **Settings > Books and backup**.

The [user guide](docs/USER_GUIDE.md) covers the rest.

## What works where

|                                                       | Windows                                       | Linux                                         | macOS                                         |
| ----------------------------------------------------- | --------------------------------------------- | --------------------------------------------- | --------------------------------------------- |
| How it was tested                                     | Automatic tests in the real app, by its maker | Built and started by CI, not tried by a person | Built and started by CI, not tried by a person |
| Invoices, e-invoices, bank, month end, adviser folder | Yes                                           | Yes                                           | Yes                                           |
| Reading receipts that are PDFs with text              | Yes                                           | Yes                                           | Yes                                           |
| Reading photos and scans of receipts                  | Yes, with Windows text recognition            | Planned, you type the amounts                 | Planned, you type the amounts                 |
| Checking for updates                                  | Not built in                                  | Not built in                                  | Not built in                                  |

## Limits you should know

- The interface is in English. Documents and reminders come in English, German or French.
- It does not fetch bank movements and does not send the VAT return.
- The VAT boxes are German. Other countries get totals by rate.
- No statement from a real bank account was tried. The layouts come from published samples and open-source readers.
- In France, invoices covered by the reform must go through a certified platform. Billwright makes the file, and you hand it over.
- The DATEV-style export follows the published layout and was not imported into DATEV.

## Privacy

Everything stays on your computer. Billwright makes no network requests of its own. Links and e-mail drafts open in your browser and mail program when you press them. The books are **not encrypted**, so protect your computer account. More in [docs/PRIVACY.md](docs/PRIVACY.md).

## Building from source

Needs Node 22.12 or newer, pnpm and Rust 1.90 or newer, plus the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```sh
pnpm install --frozen-lockfile
pnpm tauri dev      # run it
pnpm tauri build    # make an installer
```

[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) explains the tests and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) how it is built.

## Contributing

Problems and ideas are welcome. An anonymised bank statement that Billwright reads wrongly helps most. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first, and **never post real invoices or statements**.

## Licence

Copyright (C) 2026 [Waseem Anjum](https://fabwaseem.com/). Billwright is free software under the [GNU Affero General Public License, version 3 only](LICENSE), and comes without any warranty. Software, fonts and code lists by others keep their own licences, see [THIRD-PARTY.md](THIRD-PARTY.md).
