// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::matching::*;
use super::*;
use crate::core::books::Purchase;
use crate::core::doc::tests::d;
use std::collections::HashMap;

fn one(s: &str) -> Statement {
    let mut v = read(s.as_bytes()).unwrap();
    assert_eq!(v.len(), 1);
    v.remove(0)
}
fn brief(e: &Entry) -> String {
    format!(
        "{} {} | {} | {} | {}",
        e.date, e.amount.0, e.name, e.iban, e.purpose
    )
}

const SPARKASSE: &str = "\"Auftragskonto\";\"Buchungstag\";\"Valutadatum\";\"Buchungstext\";\"Verwendungszweck\";\"Glaeubiger ID\";\"Mandatsreferenz\";\"Kundenreferenz (End-to-End)\";\"Sammlerreferenz\";\"Lastschrift Ursprungsbetrag\";\"Auslagenersatz Ruecklastschrift\";\"Beguenstigter/Zahlungspflichtiger\";\"Kontonummer/IBAN\";\"BIC (SWIFT-Code)\";\"Betrag\";\"Waehrung\";\"Info\"\r\n\"DE89370400440532013000\";\"12.11.26\";\"12.11.26\";\"GUTSCHR. UEBERWEISUNG\";\"RE-2026-0011 vielen Dank \";\"\";\"\";\"NOTPROVIDED\";\"\";\"\";\"\";\"KRANICH + FEDER VERLAG GMBH\";\"DE02120300000000202051\";\"MUSTDEFFXXX\";\"1.234,56\";\"EUR\";\"Umsatz gebucht\"\r\n\"DE89370400440532013000\";\"13.11.26\";\"13.11.26\";\"KARTENZAHLUNG\";\"2026-11-12T10:11\";\"\";\"\";\"\";\"\";\"\";\"\";\"Hofladen\";\"\";\"\";\"-16,40\";\"EUR\";\"Umsatz vorgemerkt\"\r\n";

#[test]
fn german_exports_are_read_by_their_column_names() {
    let s = one(SPARKASSE);
    assert_eq!(s.account, "DE89370400440532013000");
    assert_eq!(
        brief(&s.entries[0]),
        "2026-11-12 1234.56 | KRANICH + FEDER VERLAG GMBH | DE02120300000000202051 | RE-2026-0011 vielen Dank"
    );
    assert_eq!(s.entries[0].reference, "");
    assert_eq!(s.skipped.len(), 1, "a movement the bank has not booked");

    // DKB since 2023: two name columns, a byte order mark, lines above the header.
    let dkb = "\u{feff}\"Girokonto\";\"DE89370400440532013000\"\n\"\"\n\"Kontostand vom 30.11.2026:\";\"5.000,01 €\"\n\"\"\n\"Buchungsdatum\";\"Wertstellung\";\"Status\";\"Zahlungspflichtige*r\";\"Zahlungsempfänger*in\";\"Verwendungszweck\";\"Umsatztyp\";\"IBAN\";\"Betrag (€)\";\"Gläubiger-ID\";\"Mandatsreferenz\";\"Kundenreferenz\"\n\"15.11.26\";\"15.11.26\";\"Gebucht\";\"Atelier Morgenrot\";\"Telekontor\";\"Rechnung 4471\";\"Ausgang\";\"DE02120300000000202051\";\"-49,99 €\";\"\";\"\";\"\"\n\"16.11.26\";\"16.11.26\";\"Gebucht\";\"Rösterei Nordlicht\";\"Atelier Morgenrot\";\"Danke\";\"Eingang\";\"\";\"1.000\";\"\";\"\";\"\"\n";
    let s = one(dkb);
    assert_eq!(s.account, "DE89370400440532013000");
    assert_eq!(s.entries[0].name, "Telekontor");
    assert_eq!(s.entries[0].amount, d("-49.99"));
    assert_eq!(s.entries[1].name, "Rösterei Nordlicht");
    assert_eq!(s.entries[1].amount, d("1000"));
}

#[test]
fn latin1_with_a_running_balance_proves_itself() {
    let t = "Umsatzanzeige;Datei erstellt am: 30.11.2026 10:00\n\nIBAN;DE89 3704 0044 0532 0130 00\nBank;ING\nSaldo;1.050,00;EUR\n\nBuchung;Wertstellungsdatum;Auftraggeber/Empfänger;Buchungstext;Verwendungszweck;Saldo;Währung;Betrag;Währung\n20.11.2026;20.11.2026;Müller & Söhne;Gutschrift;RE 7;1.050,00;EUR;100,00;EUR\n19.11.2026;19.11.2026;Miete;Lastschrift;November;950,00;EUR;-50,00;EUR\n";
    let (bytes, _, _) = encoding_rs::WINDOWS_1252.encode(t);
    let s = read(&bytes).unwrap().remove(0);
    assert_eq!(s.entries[0].name, "Müller & Söhne");
    assert_eq!(s.account, "DE89370400440532013000");
    assert_eq!(
        (s.opening, s.closing),
        (Some(d("1000").0), Some(d("1050").0))
    );
    assert_eq!(s.adds_up(), Some(true));
}

#[test]
fn english_and_french_exports() {
    let n26 = "\"Booking Date\",\"Value Date\",\"Partner Name\",\"Partner Iban\",Type,\"Payment Reference\",\"Account Name\",\"Amount (EUR)\",\"Original Amount\",\"Original Currency\",\"Exchange Rate\"\n2026-11-03,2026-11-03,\"Cloudbox\",,Presentment,,\"Main\",-59.90,59.90,EUR,1\n2026-11-04,2026-11-04,\"Maison Aubépine\",FR1420041010050500013M02606,Credit,\"RE-2026-0009\",\"Main\",1234.5,,,\n";
    let s = one(n26);
    assert_eq!(s.entries[0].amount, d("-59.90"));
    assert_eq!(s.entries[1].amount, d("1234.5"));
    assert_eq!(s.entries[1].purpose, "RE-2026-0009");

    let fr = "Date;Libellé;Débit euros;Crédit euros\n25/11/2026;VIR SEPA MAISON;;1 500,00\n26/11/2026;PRLV LOYER;700,00;\n";
    let s = one(fr);
    assert_eq!(s.entries[0].amount, d("1500"));
    assert_eq!(s.entries[1].amount, d("-700"));
    assert_eq!(s.entries[1].date, "2026-11-26");
}

const MT940: &str = ":20:STARTUMSE\r\n:25:37040044/0532013000\r\n:28C:00011/001\r\n:60F:C261031EUR1000,00\r\n:61:2611021102CR1234,56NTRFNONREF//ABC\r\n:86:166?00GUTSCHRIFT?109249?20EREF+NOTPROVIDED?21SVWZ+RE-2026-00?2211 Danke?30MUSTDEFFXXX?31DE02120300000000202051?32KRANICH FEDER VERL?33AG GMBH\r\n:61:2612310102D34,56NMSCNONREF\r\n:86:005?00LASTSCHRIFT?20SVWZ+Papier?32Papierhaus\r\n:62F:C261102EUR2200,00\r\n-\r\n";

#[test]
fn mt940_with_its_fields_cut_at_27_letters() {
    let s = one(MT940);
    assert_eq!(s.account, "DE89370400440532013000");
    assert_eq!(s.adds_up(), Some(true));
    assert_eq!(
        brief(&s.entries[0]),
        "2026-11-02 1234.56 | KRANICH FEDER VERLAG GMBH | DE02120300000000202051 | RE-2026-0011 Danke"
    );
    assert_eq!(s.entries[1].date, "2027-01-02", "booked in the new year");
}

/// Statements published with the MIT-licensed genkgo/camt library, versions 2, 4 and 8.
#[test]
fn published_camt_samples() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.fixtures/research/camt");
    let Ok(list) = std::fs::read_dir(dir) else {
        return;
    };
    let mut n = 0;
    for f in list.flatten() {
        let v = read(&std::fs::read(f.path()).unwrap()).unwrap();
        for s in &v {
            assert!(!s.entries.is_empty(), "{:?}", f.path());
            assert!(!s.account.is_empty(), "{:?}", f.path());
        }
        n += v.len();
    }
    assert!(n >= 6);
}

pub fn camt(rows: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.08\"><BkToCstmrStmt><Stmt><Acct><Id><IBAN>DE89370400440532013000</IBAN></Id><Ccy>EUR</Ccy></Acct><Bal><Tp><CdOrPrtry><Cd>PRCD</Cd></CdOrPrtry></Tp><Amt Ccy=\"EUR\">100.00</Amt><CdtDbtInd>CRDT</CdtDbtInd></Bal><Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy=\"EUR\">70.00</Amt><CdtDbtInd>CRDT</CdtDbtInd></Bal>{rows}</Stmt></BkToCstmrStmt></Document>"
    )
}

#[test]
fn camt_takes_a_collected_entry_apart_only_when_it_is_whole() {
    let tx = |a: &str, n: &str| {
        format!(
            "<TxDtls><Refs><EndToEndId>E-{n}</EndToEndId></Refs><Amt Ccy=\"EUR\">{a}</Amt><CdtDbtInd>DBIT</CdtDbtInd><RltdPties><Cdtr><Pty><Nm>{n}</Nm></Pty></Cdtr></RltdPties><RmtInf><Ustrd>for</Ustrd><Ustrd>{n}</Ustrd></RmtInf></TxDtls>"
        )
    };
    let entry = |parts: String| {
        camt(&format!(
            "<Ntry><Amt Ccy=\"EUR\">30.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts><Cd>BOOK</Cd></Sts><BookgDt><Dt>2026-11-02</Dt></BookgDt><NtryDtls>{parts}</NtryDtls></Ntry><Ntry><Amt Ccy=\"EUR\">5</Amt><CdtDbtInd>CRDT</CdtDbtInd><Sts>PDNG</Sts><BookgDt><Dt>2026-11-02</Dt></BookgDt></Ntry>"
        ))
    };
    let s = one(&entry(tx("10.00", "Ambos") + &tx("20.00", "Kessler")));
    assert_eq!(s.entries.len(), 2);
    assert_eq!(s.entries[1].name, "Kessler");
    assert_eq!(s.entries[1].purpose, "for Kessler");
    assert_eq!(s.adds_up(), Some(true));
    assert_eq!(s.skipped.len(), 1);
    let s = one(&entry(tx("10.00", "Ambos") + &tx("19.00", "Kessler")));
    assert_eq!(s.entries.len(), 1);
    assert_eq!(s.entries[0].amount, d("-30"));
}

#[test]
fn a_zip_of_daily_files_and_things_that_are_no_statement() {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let o = zip::write::SimpleFileOptions::default();
    for n in ["a.xml", "b.xml"] {
        z.start_file(n, o).unwrap();
        std::io::Write::write_all(&mut z, camt("<Ntry><Amt Ccy=\"EUR\">30.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts>BOOK</Sts><BookgDt><Dt>2026-11-02</Dt></BookgDt></Ntry>").as_bytes()).unwrap();
    }
    let bytes = z.finish().unwrap().into_inner();
    assert!(looks_like(&bytes));
    assert_eq!(read(&bytes).unwrap().len(), 2);
    for bad in [
        &b"%PDF-1.7 nothing"[..],
        b"",
        b"<html><body>Login</body></html>",
        b"Name;City\nA;B\n",
        b"PK\x03\x04broken",
        b":20:\r\n:25:\r\n:60F:C\r\n:61:zz\r\n",
        b"<?xml version=\"1.0\"?><!DOCTYPE x [<!ENTITY a \"b\">]><Document><BkToCstmrStmt/></Document>",
    ] {
        assert!(read(bad).is_err(), "{}", String::from_utf8_lossy(bad));
    }
    assert!(looks_like(SPARKASSE.as_bytes()) && looks_like(MT940.as_bytes()));
}

fn inv(no: &str, client: &str, open: &str) -> Owed {
    Owed {
        id: no.into(),
        number: no.into(),
        client_id: fold(client),
        client: client.into(),
        open: d(open).0,
        gross: d(open).0,
        currency: "EUR".into(),
        issued: "2026-11-01".into(),
        ..Owed::default()
    }
}
fn mv(id: &str, amount: &str, name: &str, purpose: &str) -> Movement {
    Movement {
        id: id.into(),
        date: "2026-11-10".into(),
        rest: d(amount).0,
        currency: "EUR".into(),
        name: name.into(),
        purpose: purpose.into(),
        ..Movement::default()
    }
}
fn numbers(s: &Suggestion) -> Vec<String> {
    match &s.action {
        Action::Payments { shares } => shares
            .iter()
            .map(|x| format!("{} {} {}", x.number, x.amount.0, x.discount.0))
            .collect(),
        a => vec![format!("{a:?}")],
    }
}

#[test]
fn numbers_are_found_as_people_type_them() {
    for ok in [
        "RE-2026-0011",
        "Rechnung RE 2026 0011 vom 12.11.",
        "re20260011",
        "RE-2026-00 11 Danke",
        "Rg.RE-2026-0011",
    ] {
        assert!(names_number(ok, "RE-2026-0011"), "{ok}");
    }
    for no in [
        "RE-2026-00112",
        "RE-2026-001",
        "RE-2025-0011",
        "XRE-2026-0011",
        "",
    ] {
        assert!(!names_number(no, "RE-2026-0011"), "{no}");
    }
    assert!(
        !names_number("Order 12", "12"),
        "too short to mean anything"
    );
}

#[test]
fn names_survive_banks() {
    assert!(same_party(
        "Kranich & Feder Verlag GmbH",
        "KRANICH + FEDER VERLAG"
    ));
    assert!(same_party(
        "Rösterei Nordlicht",
        "Roesterei Nordlicht Inh. K. Falk"
    ));
    assert!(same_party(
        "Kulturamt der Stadt Falkenbrück",
        "STADT FALKENBRUECK"
    ));
    assert!(!same_party(
        "Papierhaus Rautenstrauch",
        "Papierhaus Lohmann"
    ));
    assert!(!same_party("Müller GmbH", "Meier GmbH"));
    assert!(!same_party("", ""));
}

#[test]
fn matches_and_their_reasons() {
    let mut sk = inv("RE-2026-0005", "Rösterei Nordlicht", "1000.00");
    sk.skonto = Some((14, d("2").0));
    let mut chf = inv("RE-2026-0006", "Hotel Bergahorn AG", "500.00");
    chf.currency = "CHF".into();
    let mut refund = inv("GS-2026-0001", "Maison Aubépine", "50.00");
    refund.refund = true;
    let known = Known {
        owed: vec![
            inv("RE-2026-0001", "Kranich & Feder Verlag GmbH", "100.00"),
            inv("RE-2026-0002", "Kranich & Feder Verlag GmbH", "250.00"),
            inv("RE-2026-0003", "Kranich & Feder Verlag GmbH", "75.00"),
            inv("RE-2026-0004", "Edda Sommerfeld", "464.10"),
            sk,
            chf,
            refund,
        ],
        ibans: HashMap::from([("DE02120300000000202051".into(), fold("Edda Sommerfeld"))]),
        own_iban: "DE89370400440532013000".into(),
        ..Known::default()
    };
    let mut by_iban = mv("d", "464.10", "E. S.", "Exlibris");
    by_iban.iban = "DE02120300000000202051".into();
    let mut own = mv("j", "-2000", "Atelier Morgenrot", "Rücklage");
    own.iban = "DE89370400440532013000".into();
    let s = suggest(
        &[
            mv("a", "100.00", "KRANICH+FEDER", "RE-2026-0001"),
            mv("b", "325.00", "Kranich & Feder", "zwei Rechnungen"),
            by_iban,
            mv("e", "980.00", "Nordlicht", "RE-2026-0005 abzgl. 2% Skonto"),
            mv("f", "480.00", "Bergahorn", "RE-2026-0006"),
            mv("g", "-50.00", "Maison Aubepine", "GS-2026-0001"),
            mv("h", "12.00", "Unknown", "hello"),
            own,
            mv("k", "-812.00", "Finanzamt Köln-Mitte", "UST Okt"),
        ],
        &known,
    );
    let get = |id: &str| (numbers(&s[id]), s[id].sure);
    assert_eq!(get("a"), (vec!["RE-2026-0001 100.00 0".into()], true));
    // 250 + 75 is the only pair left that fits.
    assert_eq!(
        get("b"),
        (
            vec![
                "RE-2026-0002 250.00 0".into(),
                "RE-2026-0003 75.00 0".into()
            ],
            false
        )
    );
    assert_eq!(get("d"), (vec!["RE-2026-0004 464.10 0".into()], true));
    assert_eq!(get("e"), (vec!["RE-2026-0005 980.00 20.00".into()], true));
    assert_eq!(get("f"), (vec!["RE-2026-0006 500.00 0".into()], false));
    assert_eq!(get("g"), (vec!["GS-2026-0001 50.00 0".into()], true));
    assert!(!s.contains_key("h"));
    assert!(s["j"].sure && matches!(s["j"].action, Action::Aside { .. }));
    assert!(!s["k"].sure);
}

#[test]
fn part_payments_too_much_and_one_invoice_for_two_movements() {
    let known = Known {
        owed: vec![inv("RE-2026-0001", "Nordlicht", "100.00")],
        ..Known::default()
    };
    let s = suggest(
        &[mv("a", "40.00", "Nordlicht", "RE-2026-0001 Rate 1")],
        &known,
    );
    assert_eq!(numbers(&s["a"]), ["RE-2026-0001 40.00 0"]);
    assert!(!s["a"].sure && s["a"].why[1].contains("60.00 is still missing"));
    let s = suggest(&[mv("a", "140.00", "Nordlicht", "RE-2026-0001")], &known);
    assert_eq!(numbers(&s["a"]), ["RE-2026-0001 100.00 0"]);
    assert!(!s["a"].sure);
    let s = suggest(
        &[
            mv("a", "100.00", "Nordlicht", "RE-2026-0001"),
            mv("b", "100.00", "Nordlicht", "RE-2026-0001"),
        ],
        &known,
    );
    assert_eq!(s.len(), 1, "an invoice is never paid twice");
    // Paid with a bare number by a stranger is a guess, not a fact.
    let s = suggest(&[mv("a", "100.00", "J. Falk", "2026-0001")], &known);
    assert!(!s["a"].sure);
}

#[test]
fn costs_and_habits() {
    let cost = |kind, id: &str, who: &str, no: &str, gross: &str| Cost {
        kind,
        id: id.into(),
        supplier: who.into(),
        reference: no.into(),
        date: "2026-11-05".into(),
        gross: d(gross).0,
        others: vec![],
        iban: String::new(),
    };
    let known = Known {
        costs: vec![
            cost(
                CostKind::Received,
                "r",
                "Papierhaus Rautenstrauch GmbH",
                "88-1402",
                "432.57",
            ),
            cost(CostKind::Receipt, "p", "Telekontor", "", "49.99"),
            cost(CostKind::Expense, "x1", "Bahn", "", "20.00"),
            cost(CostKind::Expense, "x2", "Bahn", "", "20.00"),
        ],
        habits: HashMap::from([
            (
                fold("Cloudbox"),
                Habit {
                    category: "Software".into(),
                    vat_rate: d("19").0,
                    purchase: Purchase::EuService,
                    aside: String::new(),
                },
            ),
            (
                fold("Mira Holt"),
                Habit {
                    aside: "Private".into(),
                    ..Habit::default()
                },
            ),
        ]),
        ..Known::default()
    };
    let s = suggest(
        &[
            mv("a", "-432.57", "PAPIERHAUS RAUTENSTR", "Rg 88-1402"),
            mv("b", "-49.99", "TELEKONTOR", "Nov"),
            mv("c", "-20.00", "Bahn", ""),
            mv("e", "-59.90", "Cloudbox", "Abo"),
            mv("f", "-500", "Mira Holt", "Entnahme"),
        ],
        &known,
    );
    assert!(s["a"].sure && matches!(&s["a"].action, Action::Received { id, .. } if id == "r"));
    assert!(s["b"].sure && matches!(&s["b"].action, Action::Receipt { .. }));
    assert!(!s["c"].sure, "two of them fit equally well");
    assert!(matches!(
        &s["e"].action,
        Action::Again {
            purchase: Purchase::EuService,
            ..
        }
    ));
    assert!(matches!(&s["f"].action, Action::Aside { reason } if reason == "Private"));
}

#[test]
fn ten_thousand_movements_are_quick() {
    let known = Known {
        owed: (0..300)
            .map(|i| {
                inv(
                    &format!("RE-2026-{i:04}"),
                    &format!("Client{i} Werk"),
                    "100.00",
                )
            })
            .collect(),
        ..Known::default()
    };
    let moves: Vec<Movement> = (0..10_000)
        .map(|i| {
            mv(
                &i.to_string(),
                "-12.34",
                "Someone else",
                "Card payment 4471 at the till",
            )
        })
        .collect();
    let t = std::time::Instant::now();
    suggest(&moves, &known);
    assert!(t.elapsed().as_secs() < 8, "{:?}", t.elapsed());
}
