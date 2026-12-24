// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! A made-up business to try Billwright with. It lives in its own database, so it can
//! never use up a real invoice number. Every name, number and address is invented.

use super::types::{Client, Format, Item, Numbering, Profile, Recurring};
use super::{Store, today};
use crate::core::books::{Expense, Method, Payment};
use crate::core::derive::Share;
use crate::core::doc::{Address, Bank, DocKind, Document, Lang, Line, Party, Template, Treatment};
use crate::core::money::{Dec, parse};
use crate::core::recurring::Every;
use crate::error::Res;
use jiff::ToSpan;
use rust_decimal::Decimal;

fn d(s: &str) -> Dec {
    Dec(parse(s).unwrap_or_default())
}
fn s(x: &str) -> String {
    x.into()
}

fn party(name: &str, line1: &str, postcode: &str, city: &str, country: &str) -> Party {
    Party {
        name: s(name),
        address: Address {
            line1: s(line1),
            postcode: s(postcode),
            city: s(city),
            country: s(country),
            ..Address::default()
        },
        ..Party::default()
    }
}

fn line(name: &str, more: &str, q: &str, unit: &str, price: &str, vat: &str) -> Line {
    Line {
        id: super::new_id(),
        name: s(name),
        description: s(more),
        quantity: d(q),
        unit: s(unit),
        unit_price: d(price),
        vat_rate: d(vat),
        ..Line::default()
    }
}

pub fn profile() -> Profile {
    let mut seller = party("Atelier Morgenrot", "Lindenhof 4", "50667", "Köln", "DE");
    seller.vat_id = s("DE999000001");
    seller.tax_number = s("214/5678/0001");
    seller.contact_name = s("Mira Holt");
    seller.phone = s("+49 221 4710148");
    seller.email = s("rechnung@morgenrot.example");
    Profile {
        seller,
        bank: Bank {
            account_name: s("Atelier Morgenrot"),
            iban: s("DE89370400440532013000"),
            bic: s("BEISDEFFXXX"),
            bank_name: s("Beispielbank"),
        },
        language: Lang::De,
        template: Template::Engraved,
        vat_rates: vec![d("19"), d("7"), d("0")],
        numbering: Numbering {
            invoice: s("RE-{YYYY}-{NNNN}"),
            credit_note: s("GS-{YYYY}-{NNNN}"),
            quote: s("AN-{YYYY}-{NNNN}"),
            ..Numbering::default()
        },
        closing_de: s("Vielen Dank für die gute Zusammenarbeit."),
        closing_en: s("Thank you for working with us."),
        closing_fr: s("Merci pour votre confiance."),
        filing: crate::core::vat::Filing::Month,
        ..Profile::default()
    }
}

fn clients() -> Vec<Client> {
    let base = Client::default();
    let mut verlag = party(
        "Kranich & Feder Verlag GmbH",
        "Speicherstraße 21",
        "20457",
        "Hamburg",
        "DE",
    );
    verlag.contact_name = s("Jonas Weidner");
    verlag.email = s("buchhaltung@kranichfeder.example");
    verlag.vat_id = s("DE999000004");
    let mut stadt = party(
        "Kulturamt der Stadt Falkenbrück",
        "Rathausplatz 1",
        "49832",
        "Falkenbrück",
        "DE",
    );
    stadt.address.line2 = s("Zimmer 214");
    stadt.contact_name = s("Ilse Brandt");
    stadt.email = s("e-rechnung@falkenbrueck.example");
    let mut maison = party(
        "Maison Aubépine SARL",
        "14 rue des Tisserands",
        "69001",
        "Lyon",
        "FR",
    );
    maison.contact_name = s("Claire Vasseur");
    maison.email = s("compta@aubepine.example");
    maison.vat_id = s("FR00999000001");
    let mut kaffee = party("Rösterei Nordlicht", "Hafenweg 9", "24103", "Kiel", "DE");
    kaffee.email = s("post@nordlicht-kaffee.example");
    kaffee.vat_id = s("DE999000002");
    let mut alpen = party(
        "Hotel Bergahorn AG",
        "Seestrasse 40",
        "6003",
        "Luzern",
        "CH",
    );
    alpen.contact_name = s("Reto Amstad");
    alpen.email = s("rechnungen@bergahorn.example");
    let mut privat = party("Edda Sommerfeld", "Gartenweg 17", "51063", "Köln", "DE");
    privat.email = s("edda.sommerfeld@post.example");
    vec![
        Client {
            party: verlag,
            language: Lang::De,
            payment_days: 30,
            notes: s("Orders books twice a year. Prefers one invoice per title."),
            ..base.clone()
        },
        Client {
            party: stadt,
            language: Lang::De,
            format: Format::XrechnungCii,
            buyer_reference: s("05315000-KULTUR-61"),
            payment_days: 30,
            ..base.clone()
        },
        Client {
            party: maison,
            language: Lang::Fr,
            treatment: Treatment::ReverseCharge,
            payment_days: 30,
            ..base.clone()
        },
        Client {
            party: kaffee,
            language: Lang::De,
            ..base.clone()
        },
        Client {
            party: alpen,
            language: Lang::De,
            currency: s("CHF"),
            treatment: Treatment::OutsideScope,
            ..base.clone()
        },
        Client {
            party: privat,
            language: Lang::De,
            ..base
        },
    ]
}

fn items() -> Vec<Item> {
    [
        (
            "Gestaltung",
            "Entwurf, Satz und Reinzeichnung",
            "HUR",
            "95.00",
            "19",
        ),
        (
            "Beratung",
            "Papier, Druck und Ausstattung",
            "HUR",
            "110.00",
            "19",
        ),
        (
            "Umschlaggestaltung",
            "Zwei Entwürfe, eine Korrekturrunde",
            "LS",
            "1450.00",
            "19",
        ),
        (
            "Plakat A1, Kunstdruck",
            "Büttenpapier 300 g, nummeriert",
            "C62",
            "68.00",
            "19",
        ),
        (
            "Fadengeheftetes Buch",
            "Auflage bis 500 Stück",
            "C62",
            "24.90",
            "7",
        ),
        (
            "Nutzungsrecht, ein Jahr",
            "Einfaches Recht, deutschsprachiger Raum",
            "ANN",
            "600.00",
            "7",
        ),
        ("Fahrtkosten", "", "KMT", "0.42", "19"),
    ]
    .into_iter()
    .map(|(n, m, u, p, v)| Item {
        name: s(n),
        description: s(m),
        unit: s(u),
        unit_price: d(p),
        vat_rate: d(v),
        ..Item::default()
    })
    .collect()
}

fn doc_for(c: &Client, lines: Vec<Line>) -> Document {
    Document {
        language: c.language,
        currency: c.currency.clone(),
        fx_rate: if c.currency == "EUR" {
            d("1")
        } else {
            d("1.0637")
        },
        buyer: c.party.clone(),
        buyer_reference: c.buyer_reference.clone(),
        treatment: c.treatment,
        lines,
        notes: match c.language {
            Lang::Fr => s("Merci pour votre confiance."),
            _ => s("Vielen Dank für die gute Zusammenarbeit."),
        },
        ..Document::default()
    }
}

pub fn fill(st: &Store) -> Res<()> {
    let ago = |days: i32| today().saturating_sub(days.days()).to_string();
    st.save_profile(&profile())?;
    let mut c = vec![];
    for x in clients() {
        c.push(st.put(x)?);
    }
    for i in items() {
        st.put(i)?;
    }
    let make =
        |who: usize, days: i32, lines: Vec<Line>, f: &dyn Fn(&mut Document)| -> Res<String> {
            let mut x = doc_for(&c[who], lines);
            x.issue_date = ago(days);
            x.delivery_date = ago(days + 3);
            f(&mut x);
            st.new_draft(x, &c[who].id, c[who].format, "")
        };
    let issue = |id: &str| st.issue(id, true);
    let pay = |id: &str, days: i32, part: Option<&str>| -> Res<()> {
        let open = st.full(id)?.row.open;
        st.add_payment(Payment {
            document_id: s(id),
            date: ago(days),
            amount: part.map_or(open, d),
            method: Method::Transfer,
            ..Payment::default()
        })?;
        Ok(())
    };
    let none = |_: &mut Document| {};
    let g = |h: &str| {
        line(
            "Gestaltung",
            "Entwurf, Satz und Reinzeichnung",
            h,
            "HUR",
            "95",
            "19",
        )
    };

    // A year of ordinary work, oldest first so numbers and dates run together.
    let past: [(usize, i32, Vec<Line>, i32); 9] = [
        (
            0,
            318,
            vec![
                line(
                    "Umschlaggestaltung",
                    "„Winterkraniche“",
                    "1",
                    "LS",
                    "1450",
                    "19",
                ),
                g("6"),
            ],
            291,
        ),
        (
            3,
            287,
            vec![line(
                "Etiketten, Neugestaltung",
                "Sechs Sorten",
                "1",
                "LS",
                "2280",
                "19",
            )],
            270,
        ),
        (
            5,
            251,
            vec![line(
                "Hochzeitskarten",
                "80 Stück, Letterpress",
                "80",
                "C62",
                "4.20",
                "19",
            )],
            249,
        ),
        (
            2,
            222,
            vec![line(
                "Conception graphique",
                "Catalogue de printemps",
                "22",
                "HUR",
                "95",
                "19",
            )],
            190,
        ),
        (
            0,
            188,
            vec![
                line(
                    "Fadengeheftetes Buch",
                    "„Kleine Küstenkunde“",
                    "120",
                    "C62",
                    "24.90",
                    "7",
                ),
                g("9.5"),
            ],
            160,
        ),
        (
            4,
            151,
            vec![line(
                "Speisekarten",
                "Leinen, geprägt",
                "45",
                "C62",
                "31.50",
                "0",
            )],
            131,
        ),
        (
            3,
            118,
            vec![line(
                "Plakat A1, Kunstdruck",
                "Büttenpapier 300 g",
                "40",
                "C62",
                "68",
                "19",
            )],
            101,
        ),
        (
            1,
            92,
            vec![
                line(
                    "Ausstellungsplakate",
                    "Serie „Wasserzeichen“",
                    "1",
                    "LS",
                    "3150",
                    "19",
                ),
                line("Nutzungsrecht, ein Jahr", "", "1", "ANN", "600", "7"),
            ],
            63,
        ),
        (
            5,
            74,
            vec![line(
                "Exlibris",
                "Kupferstich, 100 Abzüge",
                "1",
                "LS",
                "390",
                "19",
            )],
            70,
        ),
    ];
    for (who, on, lines, paid) in past {
        let id = make(who, on, lines, &none)?;
        issue(&id)?;
        pay(&id, paid, None)?;
    }

    // A quote with deposit and final invoice.
    let quote = make(
        0,
        66,
        vec![
            line(
                "Buchgestaltung",
                "„Atlas der stillen Orte“, 240 Seiten",
                "1",
                "LS",
                "5200",
                "19",
            ),
            line(
                "Fadengeheftetes Buch",
                "Vorzugsausgabe",
                "60",
                "C62",
                "24.90",
                "7",
            ),
        ],
        &|x| {
            x.kind = DocKind::Quote;
            x.intro = s("Gern biete ich Ihnen die Gestaltung und Herstellung wie besprochen an.");
        },
    )?;
    st.send_quote(&quote)?;
    let dep = st.deposit_from_quote(&quote, Share::Percent(d("30")))?;
    redate(st, &dep, &ago(60), &c[0])?;
    issue(&dep)?;
    pay(&dep, 41, None)?;

    // Late, part paid, corrected and still open ones.
    let late = make(
        3,
        49,
        vec![
            line(
                "Kaffeetüten, Druckdaten",
                "Vier Formate",
                "1",
                "LS",
                "860",
                "19",
            ),
            g("4.5"),
        ],
        &none,
    )?;
    issue(&late)?;
    st.note_letter(&late, 0)?;
    st.note_letter(&late, 1)?;
    let wrong = make(
        2,
        40,
        vec![line(
            "Direction artistique",
            "Séance photo",
            "2",
            "DAY",
            "880",
            "19",
        )],
        &none,
    )?;
    issue(&wrong)?;
    let note = st.credit_note(&wrong)?;
    redate(st, &note, &ago(38), &c[2])?;
    issue(&note)?;
    let right = make(
        2,
        38,
        vec![line(
            "Direction artistique",
            "Séance photo, une journée",
            "1",
            "DAY",
            "880",
            "19",
        )],
        &none,
    )?;
    issue(&right)?;
    let part = make(
        4,
        30,
        vec![line(
            "Gästebuch",
            "Halbleder, blindgeprägt",
            "6",
            "C62",
            "210",
            "0",
        )],
        &none,
    )?;
    issue(&part)?;
    pay(&part, 12, Some("600"))?;
    let end = st.invoice_from_quote(&quote)?;
    redate(st, &end, &ago(11), &c[0])?;
    issue(&end)?;
    st.note_letter(&end, 0)?;
    let open = make(
        1,
        6,
        vec![line(
            "Faltblatt „Offene Ateliers“",
            "Gestaltung und Satz",
            "14",
            "HUR",
            "95",
            "19",
        )],
        &|x| x.order_reference = s("4500-2210"),
    )?;
    issue(&open)?;

    // Work in progress.
    make(
        3,
        0,
        vec![
            line(
                "Schaufensterbeschriftung",
                "Entwurf und Montageplan",
                "1",
                "LS",
                "640",
                "19",
            ),
            g("3"),
        ],
        &|x| {
            x.intro = s("Für die Gestaltung Ihres Ladens am Hafenweg berechne ich:");
            x.skonto_days = 7;
            x.skonto_percent = d("2");
        },
    )?;
    let q = make(
        5,
        3,
        vec![line(
            "Familienstammbaum",
            "Kalligrafie auf Bütten, 50 × 70 cm",
            "1",
            "LS",
            "780",
            "19",
        )],
        &|x| x.kind = DocKind::Quote,
    )?;
    st.send_quote(&q)?;

    for (days, who, no, cat, what, net, rate) in [
        (
            305,
            "Papierhaus Rautenstrauch",
            "88-1204",
            "Material",
            "Büttenpapier, 300 Bogen",
            "412.50",
            "19",
        ),
        (
            262,
            "Schriftgießerei Ambos",
            "2041",
            "Software and fonts",
            "Font licence",
            "240.00",
            "19",
        ),
        (
            201,
            "Druckwerk Süd",
            "R-7719",
            "Subcontractors",
            "Printing, coastal guide",
            "1180.00",
            "7",
        ),
        (
            133,
            "Bahnreise Köln–Hamburg",
            "KX93P",
            "Travel",
            "Meeting with publisher",
            "126.17",
            "7",
        ),
        (
            96,
            "Hofladen Atelierhaus",
            "",
            "Rent",
            "Studio rent, quarter",
            "1950.00",
            "0",
        ),
        (
            58,
            "Papierhaus Rautenstrauch",
            "88-1377",
            "Material",
            "Cotton paper, book blocks",
            "538.20",
            "19",
        ),
        (
            27,
            "Telekontor",
            "4471-10",
            "Office",
            "Phone and internet",
            "42.01",
            "19",
        ),
        (
            9,
            "Farbmühle Kessler",
            "F-3310",
            "Material",
            "Printing inks",
            "164.90",
            "19",
        ),
    ] {
        let net = d(net);
        st.put(Expense {
            date: ago(days),
            supplier: s(who),
            reference: s(no),
            category: s(cat),
            description: s(what),
            net,
            vat_rate: d(rate),
            vat: Dec(crate::core::money::percent_of(net.0, d(rate).0)),
            ..Expense::default()
        })?;
    }

    let mut plan = doc_for(
        &c[3],
        vec![line(
            "Betreuung Verpackungsdesign",
            "Monatspauschale",
            "1",
            "MON",
            "280",
            "19",
        )],
    );
    plan.kind = DocKind::Invoice;
    let start = today()
        .first_of_month()
        .checked_add(1.month())
        .unwrap_or_else(|_| today());
    st.put(Recurring {
        name: s("Packaging retainer"),
        client_id: c[3].id.clone(),
        document: plan,
        every: Every::Month,
        start: start.to_string(),
        ..Recurring::default()
    })?;
    received(st)?;
    bank(st)?;
    Ok(())
}

fn redate(st: &Store, id: &str, on: &str, c: &Client) -> Res<()> {
    let f = st.full(id)?;
    let mut x = f.document;
    x.issue_date = s(on);
    if x.kind != DocKind::CreditNote
        && let Ok(day) = on.parse::<jiff::civil::Date>()
    {
        x.due_date = day
            .saturating_add((c.payment_days as i32).days())
            .to_string();
    }
    if x.delivery_date.is_empty() {
        x.delivery_date = s(on);
    }
    st.save_draft(id, x, &c.id, f.format)
}

/// Two e-invoices from invented suppliers: a sound one and one with typical mistakes.
fn received(st: &Store) -> Res<()> {
    let me = profile().seller;
    let mut from = party(
        "Papierhaus Rautenstrauch GmbH",
        "Mühlenkamp 88",
        "33330",
        "Gütersloh",
        "DE",
    );
    from.vat_id = s("DE999000005");
    from.email = s("rechnung@rautenstrauch.example");
    from.phone = s("+49 221 4710010");
    from.contact_name = s("Vertrieb");
    let ago = |n: i32| today().saturating_sub(n.days()).to_string();
    let mut x = Document {
        number: s("88-1402"),
        issue_date: ago(5),
        due_date: today().saturating_add(9.days()).to_string(),
        delivery_date: ago(7),
        language: Lang::De,
        seller: from,
        buyer: me,
        bank: Bank {
            account_name: s("Papierhaus Rautenstrauch GmbH"),
            iban: s("DE02120300000000202051"),
            ..Bank::default()
        },
        lines: vec![
            line(
                "Büttenpapier 300 g",
                "Format 70 × 100 cm",
                "250",
                "C62",
                "1.38",
                "19",
            ),
            line("Lieferung", "", "1", "LS", "18.50", "19"),
        ],
        ..Document::default()
    };
    let good = super::documents::paper_hybrid(&x)?;
    st.receive("Rechnung 88-1402.pdf", &good)?;
    x.number = s("F-3388");
    x.seller = party("Farbmühle Kessler", "Am Wehr 3", "97070", "Würzburg", "DE");
    x.seller.vat_id = s("999000005");
    x.bank = Bank::default();
    x.lines = vec![line(
        "Offsetfarbe Schwarz",
        "2,5 kg",
        "4",
        "C62",
        "41.20",
        "19",
    )];
    x.due_date.clear();
    // Broken on purpose: the total no longer matches the lines.
    let xml = super::documents::xml_of(&x, Format::Hybrid)
        .replace(
            "<ram:GrandTotalAmount>196.11",
            "<ram:GrandTotalAmount>199.11",
        )
        .replace(
            "<ram:DuePayableAmount>196.11",
            "<ram:DuePayableAmount>199.11",
        );
    st.receive("kessler_F-3388.xml", xml.as_bytes())?;
    Ok(())
}

/// (days ago, name, account, purpose, amount), oldest first.
type Move<'a> = (i32, &'a str, &'a str, String, String);

/// A statement in the format banks offer as CAMT.053.
fn camt(opening: Decimal, moves: &[Move]) -> (String, Decimal) {
    let ago = |n: i32| today().saturating_sub(n.days()).to_string();
    let mut balance = opening;
    let mut entries = String::new();
    for (days, name, iban, purpose, amount) in moves {
        let a = d(amount).0;
        balance += a;
        let (mark, role) = if a.is_sign_negative() {
            ("DBIT", "Cdtr")
        } else {
            ("CRDT", "Dbtr")
        };
        let day = ago(*days);
        entries += &format!(
            "<Ntry><Amt Ccy=\"EUR\">{}</Amt><CdtDbtInd>{mark}</CdtDbtInd><Sts>BOOK</Sts>\
             <BookgDt><Dt>{day}</Dt></BookgDt><ValDt><Dt>{day}</Dt></ValDt><NtryDtls><TxDtls>\
             <RltdPties><{role}><Nm>{}</Nm></{role}><{role}Acct><Id><IBAN>{iban}</IBAN></Id></{role}Acct></RltdPties>\
             <RmtInf><Ustrd>{}</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>",
            a.abs(),
            name.replace('&', "&amp;"),
            purpose.replace('&', "&amp;"),
        );
    }
    let bal = |code: &str, v: Decimal, days: i32| {
        format!(
            "<Bal><Tp><CdOrPrtry><Cd>{code}</Cd></CdOrPrtry></Tp><Amt Ccy=\"EUR\">{v}</Amt>\
             <CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>{}</Dt></Dt></Bal>",
            ago(days)
        )
    };
    let (first, last) = (
        moves.first().map_or(0, |m| m.0),
        moves.last().map_or(0, |m| m.0),
    );
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.08\">\
         <BkToCstmrStmt><Stmt><Id>1</Id><FrToDt><FrDtTm>{}T00:00:00</FrDtTm><ToDtTm>{}T00:00:00</ToDtTm></FrToDt>\
         <Acct><Id><IBAN>{}</IBAN></Id><Ccy>EUR</Ccy></Acct>{}{}{entries}</Stmt></BkToCstmrStmt></Document>",
        ago(first),
        ago(last),
        profile().bank.iban.replace(' ', ""),
        bal("OPBD", opening, first),
        bal("CLBD", balance, last),
    );
    (xml, balance)
}

/// Two statements and a receipt: the older one is done, the newer one shows what
/// Billwright finds by itself.
fn bank(st: &Store) -> Res<()> {
    let rows = st.rows()?;
    let number = |client: &str, on: i32| {
        let day = today().saturating_sub(on.days()).to_string();
        rows.iter()
            .find(|r| {
                r.client.starts_with(client)
                    && r.issue_date == day
                    && !matches!(r.kind, DocKind::Quote | DocKind::CreditNote)
            })
            .map(|r| (r.number.clone(), r.gross.0))
            .unwrap_or_default()
    };
    let verlag = "DE93999999990000000001";
    let lyon = "FR1420041010050500013M02606";
    let paper = "DE02120300000000202051";
    let cloud = "IE64IRCE92050112345678";
    let me = "DE66999999990000000002";
    let (edda, edda_sum) = number("Edda", 74);
    let (stadt, stadt_sum) = number("Kulturamt", 92);
    let (dep, dep_sum) = number("Kranich", 60);
    let (right, right_sum) = number("Maison", 38);
    let (hotel, _) = number("Hotel", 30);
    let old: Vec<Move> = vec![
        (70, "Edda Sommerfeld", "", edda, edda_sum.to_string()),
        (
            63,
            "Stadt Falkenbrück Stadtkasse",
            "DE39999999990000000003",
            format!("Rechnung {stadt}"),
            stadt_sum.to_string(),
        ),
        (
            61,
            "Schriftwolke Ltd",
            cloud,
            s("Font library, subscription"),
            s("-24.00"),
        ),
        (
            57,
            "PAPIERHAUS RAUTENSTRAUCH GMBH",
            paper,
            s("Rechnung 88-1377"),
            s("-640.46"),
        ),
        (
            50,
            "Lioba Morgenrot",
            me,
            s("Privatentnahme"),
            s("-1800.00"),
        ),
        (
            41,
            "Kranich & Feder Verlag GmbH",
            verlag,
            format!("Anzahlung {dep}"),
            dep_sum.to_string(),
        ),
    ];
    let (xml, balance) = camt(d("6214.80").0, &old);
    st.add_statements("Kontoauszug 1.xml", xml.as_bytes())?;
    st.book_sure()?;
    let open = |who: &str| -> Res<String> {
        Ok(st
            .bank()?
            .rows
            .into_iter()
            .find(|r| r.state == super::bank::LineState::Open && r.line.entry.name.starts_with(who))
            .map(|r| r.line.id)
            .unwrap_or_default())
    };
    use super::bank::Booking;
    use crate::core::books::Purchase;
    st.book(
        &open("Schriftwolke")?,
        Booking::New {
            expense: Box::new(Expense {
                date: today().saturating_sub(61.days()).to_string(),
                supplier: s("Schriftwolke Ltd"),
                category: s("Software and fonts"),
                description: s("Font library, subscription"),
                net: d("24"),
                vat_rate: d("19"),
                purchase: Purchase::EuService,
                ..Expense::default()
            }),
        },
    )?;
    st.book(
        &open("Lioba")?,
        Booking::Aside {
            reason: s("Private"),
        },
    )?;

    let new: Vec<Move> = vec![
        (
            31,
            "Schriftwolke Ltd",
            cloud,
            s("Font library, subscription"),
            s("-24.00"),
        ),
        (
            26,
            "Telekontor GmbH",
            "DE12999999990000000004",
            s("Kundennr. 77120 Rechnung 4471-10"),
            s("-49.99"),
        ),
        (
            20,
            "Lioba Morgenrot",
            me,
            s("Privatentnahme"),
            s("-1800.00"),
        ),
        (
            14,
            "LICHTHOF FOTOBEDARF",
            "",
            s("Kartenzahlung Köln"),
            s("-86.51"),
        ),
        (
            12,
            "Hotel Bergahorn AG",
            "CH9300762011623852957",
            format!("{hotel} Teilzahlung CHF 600.00"),
            s("638.40"),
        ),
        (
            9,
            "Farbmuehle Kessler",
            "DE82999999990000000005",
            s("RNr F-3310"),
            s("-196.23"),
        ),
        (
            5,
            "MAISON AUBEPINE",
            lyon,
            format!("Facture {right}"),
            right_sum.to_string(),
        ),
        (
            4,
            "Roesterei Nordlicht",
            "DE55999999990000000006",
            s("Abschlag, Rest folgt"),
            s("500.00"),
        ),
        (
            3,
            "PAPIERHAUS RAUTENSTRAUCH GMBH",
            paper,
            s("88-1402"),
            s("-432.57"),
        ),
        (
            2,
            "SB-Tank Aachener Str",
            "",
            s("Kartenzahlung"),
            s("-61.18"),
        ),
    ];
    let (xml, _) = camt(balance, &new);
    st.add_statements("Kontoauszug 2.xml", xml.as_bytes())?;

    let day = today().saturating_sub(14.days());
    let slip = crate::core::pdf::record(&crate::core::pdf::Record {
        who: s("Lichthof Fotobedarf"),
        title: s("Quittung 20418"),
        line: format!("Hohe Straße 12, 50667 Köln, {}", day.strftime("%d.%m.%Y")),
        sections: vec![crate::core::pdf::Section {
            title: String::new(),
            intro: String::new(),
            head: vec![("Artikel", 0.7, false), ("EUR", 0.3, true)],
            rows: vec![
                vec![s("Barytpapier 30 × 40, 25 Blatt"), s("62,90")],
                vec![s("Retuschefarbe Schwarz"), s("9,80")],
                vec![s("Netto"), s("72,70")],
                vec![s("MwSt 19 %"), s("13,81")],
            ],
            sum: Some(vec![s("Gesamtbetrag"), s("86,51")]),
        }],
        created: (2026, 1, 1, 0, 0, 0),
    })?;
    let text = crate::ocr::text_of(&slip);
    st.take_receipt("Quittung Lichthof.pdf", &slip, text.as_deref())?;
    Ok(())
}

#[cfg(test)]
pub fn one_draft(st: &Store, net: &str) -> String {
    let c = st.put(clients().remove(0)).unwrap();
    let mut x = doc_for(&c, vec![line("Gestaltung", "", "1", "LS", net, "19")]);
    x.delivery_date = today().to_string();
    st.new_draft(x, &c.id, c.format, "").unwrap()
}
