# Security

## Reporting a problem

Please report it privately with GitHub's form: [Report a vulnerability](https://github.com/fabwaseem/billwright/security/advisories/new). Do not open a public issue. Leave real invoices and statements out of the report.

Billwright is kept by one person in their free time. There is no guaranteed answer time and no reward. Only the newest version gets fixes.

## What Billwright protects, and how

No outside party has audited it. These measures have automatic tests:

- **Hostile files.** Statements, e-invoices, receipts and contact files are read by Rust code with limits on size and number. XML entities are refused. Damaged files, oversized zips and extremely nested XML are tested.
- **The window.** Its content policy allows only its own scripts and no internet connection. It has no general access to files or programs and can only ask for whole actions such as "save the PDF".
- **Issued invoices.** The database refuses changes, and a chained log shows changes made behind the app's back.
- **Exports.** Cells that a spreadsheet could run as a formula are made harmless. File names cannot lead out of the adviser's zip or out of a restored backup.

## What it does not protect against

- **The books are not encrypted.** Anyone who can use your computer account can read them.
- Someone with full control of the computer could rebuild the whole log. Keep its seal somewhere else, for example with your adviser.
- The adviser's folder and the backup are ordinary zips without a password.
- Installers are not signed. Check them as [docs/INSTALL.md](docs/INSTALL.md) describes.

Some libraries that Billwright gets through others (`chrono`, `rustybuzz`, `ttf-parser`) are marked as no longer maintained. No vulnerability is known in them as of December 2026.
