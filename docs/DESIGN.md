# Billwright design

**A fine stationer.** Someone sits at a desk with good paper, one pen and a ledger. The app has a desk
(the window), a sheet (the invoice) and a book (the list of invoices). Nothing else competes.

**Signature: the invoice is the interface.** You write on the page itself. The sheet on screen has the
proportions, typefaces and rules of the PDF, so there is no form beside a preview.

**Recurring mark:** the accountant's double rule. A single hairline above a total, a double rule under
it. It closes every sum in the app and on paper, and it is cut into the icon.

## Colour

| Token  | Light     | Dark                           | Use                                          |
| ------ | --------- | ------------------------------ | -------------------------------------------- |
| desk   | `#E6DECB` | `#16120E`                      | window behind everything                     |
| ledger | `#F4EEE0` | `#1F1A15`                      | lists, side panels                           |
| sheet  | `#FFFDF7` | `#2A241D`                      | inputs, menus, dialogs; paper in light       |
| ink    | `#241E1A` | `#F0E7D8`                      | text                                         |
| muted  | `#62574C` | `#B8AA96`                      | secondary text                               |
| rule   | `#D6CAB3` | `#3F362C`                      | hairlines                                    |
| edge   | `#A3957E` | `#7D6F5D`                      | borders of controls                          |
| ox     | `#6B1E28` | `#E09A9B` text, `#8E2F3B` fill | the seal: primary action, selection, overdue |
| moss   | `#3B5730` | `#A9C493`                      | paid                                         |
| ochre  | `#75500F` | `#E0B96E`                      | attention                                    |

Oxblood is rationed: one filled button per screen, the mark of the current item, and the seal. Dark is
lamplight on a dark desk: warm brown-black, never inverted grey. The page you write on is cream paper in low light
(`#EFE6D3`).
The _Proof_ always shows real white paper, because that is what the client receives.

## Type

- **Libertinus Serif** for documents, page names and figures in ledgers. Old-style warmth, true tabular
  lining figures.
- **Libertinus Sans** for the interface at 14 px. It is drawn to sit beside the serif, so labels and
  document read as one house style.
- Sizes: 12, 13, 14, 16, 20, 27. Amounts are right-aligned `tabular-nums lining-nums`.
- Both are OFL-1.1 and bundled.

## Space, shape, depth

- 4 px base. Controls 30 px high, rows 36 px, toolbar 44 px, title bar 36 px.
- Radius 3 px on controls, 0 on the sheet and on ledgers. Paper has corners.
- Depth only where something lies on something: the sheet on the desk, a menu on the page.
- Structure comes from rules (lines), not from boxes.

## Motion

140 ms for menus and panels, 200 ms for the inspector, 220 ms for the seal when an invoice is issued.
The seal is the one flourish: it presses onto the sheet once. No motion on typing, moving through rows or
switching screens. `prefers-reduced-motion` removes all of it.

## Voice

Plain and exact. Says what happened and what to do. Never "valid" or "compliant", only what was checked.

## Bank and month end

- The filled green dot means two facts agree, the open one means a guess. The words "This fits" and "This may fit" say it too.
- A suggestion always comes with its reasons. There is no score and no percentage.
- The VAT return lies on `sheet`, the colour of paper, because it is copied to a form. What is missing lies on `ledger`.
- Ticks are for finished work only. Ochre is for a date or number that needs a look, oxblood for what is wrong.
