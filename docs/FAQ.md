# Questions and answers

**What does it cost?** Nothing. Billwright is free software under the AGPL-3.0.

**Is it certified, or GoBD-compliant?** No. It locks issued invoices, numbers them without gaps and keeps a chained log, but nobody has certified it. Rules also apply to how *you* work. Ask your adviser.

**Can I rely on the VAT numbers?** Compare them before you file. They are only as good as the documents and the VAT treatment you chose. [COMPLIANCE.md](COMPLIANCE.md) says what was checked and what was not.

**Does it send my VAT return?** No. You type or copy the boxes into ELSTER.

**Why does it not connect to my bank?** That would need a service in between and your bank login. Downloading a statement takes a minute and keeps both out of it.

**My bank's CSV is not understood.** Try CAMT first, which most German banks offer. If CSV is all you have, open an issue with the header line and two invented rows.

**Can I use it in France?** For writing invoices and Factur-X files, yes. Invoices covered by the reform must be sent through a certified platform, and Billwright is not one.

**Can I use it outside Germany and France?** Invoices follow the European standard EN 16931. The VAT boxes at month end are German. Everywhere else you get totals by rate.

**Why can't I change an issued invoice?** Your client may already have it. Write a credit note and a new invoice.

**Can two people use the same books?** No. The books belong to one computer account.

**Windows or macOS warns me about the installer.** It is not signed. [INSTALL.md](INSTALL.md) shows how to check the file.

**Which files should I keep?** Keep the backup zip. It holds the original PDFs and XML files with readable names.
