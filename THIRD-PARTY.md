# Work by others in Billwright

The complete list, with every licence text, is in [src-tauri/THIRD-PARTY-NOTICES.txt](src-tauri/THIRD-PARTY-NOTICES.txt). It is installed with the app and opens from **Settings > Appearance and about > Licences of others**. `python scripts/notices.py` writes it again after a change of dependencies. It covers the libraries of all three systems, so a single installer contains fewer.

| What                          | Licence                                                                                                                |
| ----------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| Rust and JavaScript libraries | MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, 0BSD, Unlicense, CC0-1.0, BSL-1.0 and, for a few used unchanged, MPL-2.0 |
| Libertinus fonts              | SIL Open Font License 1.1                                                                                              |
| EN 16931 code lists from CEN  | EUPL-1.2, which names the AGPL-3.0 as a compatible licence                                                             |

All of these may be distributed together with AGPL-3.0 software. The Linux AppImage also carries system libraries such as WebKitGTK (LGPL).

The test tools (KoSIT validator, Mustang, veraPDF, published test cases) are downloaded separately and are not part of this repository or the app.
