# E-invoice standards: what was used, built and checked

Looked up on 2026-12-24. This page records what was tested. It is **not** a certificate, and
**Billwright does not give tax advice.**

## Versions in force

| Specification | Version used | Source |
|---|---|---|
| EN 16931-1 semantic model | 2017 edition, through the published validation artefacts | https://github.com/ConnectingEurope/eInvoicing-EN16931 |
| CEN validation artefacts | 1.3.17 (2026-10-12, effective 2026-11-15), UBL 2.1 and CII D16B | same repository and the [EC registry](https://ec.europa.eu/digital-building-blocks/sites/display/DIGITAL/Registry+of+supporting+artefacts+to+implement+EN16931) |
| EC code lists | v18.0, EAS 17.0, VATEX 9.0 | EC registry |
| XRechnung | 3.0.2 (specification of 2024-06-20, bundle "Summer 2026 Bugfix" of 2026-08-31) | https://xeinkauf.de/xrechnung/versionen-und-bundles/ |
| XRechnung Schematron | 2.6.0 | https://github.com/itplr-kosit/xrechnung-schematron |
| ZUGFeRD / Factur-X | EN 16931 profile. Current: ZUGFeRD 2.6 = Factur-X 1.10 (December 2026) | https://www.ferd-net.de/standards/zugferd |
| PDF/A-3 | ISO 19005-3, level B | checked with veraPDF 1.30.4 |
| EPC QR code | EPC069-12, version 002, SCT | implemented from its published field list |

Notes on these sources:

- The EN 16931 standard is sold, and its text was **not** read. The rules come from the official
  Schematron sources that CEN and KoSIT publish.
- A 2026 edition of EN 16931-1 exists. Secondary sources disagree on its exact dates. The artefacts
  above still implement the 2017 edition, and so does Billwright.
- XRechnung 3.0.2 is stated to be in force until at least 2027-07-31. Version 4.0.0 was published as a
  pre-version on 2026-09-15 with a final version expected in spring 2027. **Billwright needs an update
  for it.**
- The Factur-X 1.10 dates come from a search result. The FNFE page answered HTTP 503, so it was not
  read directly. The profile identifier, XMP schema and file names were taken from the source of the
  open-source Mustang project 2.27.0.

## Checked with official and independent validators

Run `bash scripts/validate-official.sh` after `cargo test`. The tools are test tools only: they sit
in `.fixtures/validators` and are not shipped.

| Tool | Version | Input | Result |
|---|---|---|---|
| KoSIT Validator with the XRechnung configuration of 2026-08-31 | 1.6.3 | 68 XML files: 17 kinds of document, each as EN 16931 and XRechnung, each in CII and UBL | 68 accepted, 0 rejected (XML schema and Schematron) |
| Mustang CLI, which includes veraPDF | 2.27.0 / 1.30.4 | 5 PDFs covering the three designs, a logo and a several-page invoice | all compliant with PDF/A-3b, embedded XML valid |

The KoSIT tool reports 69 because the script also feeds one of the 68 files through standard input.

### Files broken on purpose

`python scripts/validate-broken.py` breaks good files and checks that the same tools object.

| Broken | How | Result |
|---|---|---|
| 28 XML files (EN 16931 and XRechnung, CII and UBL) | wrong total, wrong VAT, no number, no seller name, unknown currency, unknown unit, unknown element | every fault reported with the expected rule; 26 refused. The unknown unit (BR-CL-23) is only a warning in KoSIT's XRechnung scenario, so those 2 were accepted |
| 3 PDFs | wrong PDF/A part, fonts not embedded, attachment without its relationship | all 3 not PDF/A compliant |

Mustang also prints the notice BR-DE-21 for the PDFs. It says the profile is not XRechnung, which is
right: those files use the EN 16931 profile.

The 17 kinds: domestic with two rates and discounts, credit note, deposit, final invoice with a
deposit deducted, fixed discount, standard and exempt mixed, zero rated, small business, reverse
charge, intra-EU supply, export, exempt, outside scope, small business without a VAT ID, foreign
currency, service period, and French *franchise en base*.

## Billwright's own checker

Billwright has its own rule checker, written in Rust, for invoices you receive and before you issue
one. It was compared with the test cases CEN and KoSIT publish next to their rules:

| Published cases | Agree | Differ |
|---|---|---|
| CEN unit cases | 1,045 | 0 |
| KoSIT XRechnung cases | 1,222 | 0 |
| CEN example invoices (no error expected) | 34 | 0 |

A few rules overlap. There a case counts as agreeing when the equivalent rule fires: BR-50 with BR-61,
BR-CL-17 with BR-CL-18, BR-S/IG/IP-09 with BR-CO-17, and PEPPOL-R120 with BR-22/24/26.

### Rules the built-in checker does not check

- **XML schema.** A file that breaks the CII or UBL schema can still open in Billwright.
- All syntax-binding rules: UBL-CR, UBL-SR, UBL-DT, CII-SR, CII-DT.
- EN 16931: BR-17, BR-54, BR-65, BR-CO-05 to 08 and BR-CO-21 to 24, BR-B-01 and 02 (Italian split
  payment), and code list rules BR-CL-03, 06, 07, 10, 11, 13, 15, 21 and 24.
- XRechnung: BR-DE-CVD (clean vehicles), BR-DEX (the extension), BR-TMP-3 to 7, BR-TMP-CVD-01.
- PEPPOL rules in the XRechnung set: R008, R043, R044, R053, R054, R101.
- Factur-X's own Schematron, and national rules of France or other countries.
- Whether the facts are true: a VAT ID is checked for its form, never looked up.

For this reason the app says "no problems found in the rules Billwright checks", never "valid" or
"compliant".

BR-CO-25 (a due date or payment terms when an amount is due) was dropped from the CEN artefacts in
1.3.16, but the standard still contains it, so Billwright checks it.

## Tax rules

The VAT engine works in decimals and follows EN 16931: line amounts are rounded, VAT is calculated once
per category and rate, and document discounts are divided so no cent is lost. The special cases print a
standard sentence in English, German or French, which the user can change. The user chooses the treatment;
Billwright does not decide whether it applies.

## VAT return by box

Month end puts sales and purchases into the boxes of the German return (USt 1 A). It is a working paper, not a filed return.

- Boxes 21, 35, 36, 41, 43, 45 to 48, 60 to 62, 66, 67, 81, 83 to 86, 89, 93, 95 and 98 were compared with the text of the
  **official 2021 form**. Bases are cut to whole euros there, and so they are here.
- Box 87 (0 %) and the statement that the other numbers still hold in 2026 come from **one secondary source**
  ([Norman](https://norman.finance/de/blog/formular-fuer-umsatzsteuervoranmeldung.md)). The official 2026 form could not be
  read, because the ministry's site asks for a captcha. No 2027 form was found. **Compare the boxes with ELSTER once a year.**
- The due date is the tenth of the next month, a month later with a standing extension, and Monday after a weekend. Public
  holidays are not known to the app.
- Not covered: special cases such as margin schemes, triangular trade, cars and private use, corrections of input VAT and the
  yearly return.
- Billwright does not decide how a sale or purchase is taxed. It follows what the user chose.

## Sending

Billwright creates files. It does not transmit them and is not connected to Peppol or to a tax authority.
**In France, invoices covered by the reform must be issued through a certified platform
(plateforme agréée).** A file from Billwright still has to be given to such a platform.

## Record keeping

The locked invoices and hash-chained logbook make later changes visible. They are not a GoBD
certificate, and someone with full control of the computer could rebuild the whole chain. Writing down the
logbook's seal outside the computer, for example with the monthly export, closes that gap.
