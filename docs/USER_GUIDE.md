# User guide

Billwright is not tax advice. It calculates with what you enter and choose.

Shortcuts are written for Windows and Linux. On a Mac, use Cmd instead of Ctrl. Press F1 in the app for the full list.

## Sample books

**Look around with sample books** opens an invented design studio with a few months of work. Nothing you do there touches your own books. **Go to mine** at the top leads back, and **Settings > Books and backup > Reset sample** puts it back as it was.

## Writing an invoice

Press **New invoice** (Ctrl+N) and type on the page. Enter in the last price adds a line. **Details** beside the page holds language, design, VAT treatment, currency, discounts and references. **Checks** lists what is still wrong and shows you where. **Proof** (Ctrl+P) shows the real PDF.

**Issue invoice** gives it its number and locks it. Read the total in the dialog first, because this cannot be undone. Mistakes are corrected with a credit note, under **More**.

On an issued invoice:

- **Save** (Ctrl+S) writes the PDF with the e-invoice inside, or an XRechnung file.
- **Send** (Ctrl+E) opens a draft in your mail program. Mail programs do not take attachments from other apps this way, so drag the PDF in yourself.
- **Record payment** and **Remind** do what they say. Reminders come in three languages and three tones.

Quotes work the same way and turn into an invoice or a deposit invoice. **Recurring** makes a draft on the first day of each period and never issues one by itself.

## Adding files

Press Ctrl+O or drop files and folders anywhere on the window. Billwright tells statements, e-invoices and receipts apart. A summary says what was left out and why.

## Bank

Download the statement from your bank as **CAMT** (best), **MT940** or **CSV**. A download that overlaps an older one is fine, because movements are counted once.

- A **filled dot** means that two facts agree, for example the amount and the invoice number.
- An **open dot** is a guess. The reasons are listed when you choose the movement.
- **Book it** or Enter accepts the suggestion. **Something else** lets you pick another document.
- **Book … sure ones** books all filled dots at once. Every booking can be undone.
- **Set aside** is for private money and transfers between your own accounts.

## Receipts and expenses

Receipts wait under **Expenses > Receipts to book** with what could be read from them. Look at each value before you save. Photos and scans can only be read on Windows so far. On Linux and macOS you type the amounts beside the picture.

**VAT is** matters for the return. Choose *Reverse charge* for services from abroad that name no VAT.

## Received e-invoices

Billwright shows an XRechnung or ZUGFeRD file as a page and explains problems. "No problems found in the rules Billwright checks" does not mean that the invoice is right.

If a client sends **your own** invoice back, add that file. **Write it properly** makes a new draft from the same data.

## Month end

On the left is what is missing: movements without a document, receipts not booked, gaps in the statement. On the right is the VAT return by box. Open a row to see its documents, and click a number to copy it.

1. Settle what is missing.
2. Compare the numbers and type them into ELSTER. Billwright sends nothing.
3. Press **Mark as filed**. If something changes later, Billwright says which box and by how much.
4. **Hand over** makes one zip for your adviser with documents, statements, lists and an overview.

Choose under **Settings > Accountant** whether you file every month or quarter, whether VAT counts when you are paid (*Ist-Versteuerung*) and whether you have a standing extension. The due date does not know public holidays. [COMPLIANCE.md](COMPLIANCE.md) lists the boxes and what is not covered.

## Bringing clients over

**Clients > Bring clients** reads CSV files and vCards from other programs. You choose whom to add, and it can be undone.

## Backup

**Settings > Books and backup > Export everything** writes one zip with the database, all files, readable copies of your invoices and lists for a spreadsheet. **Restore** checks a backup before it replaces anything and keeps the books you had.

## Keeping proof

**Logbook > Check everything** makes sure that no issued invoice was changed. Copy the seal shown there to a place outside your computer from time to time.
