// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::sample::{self, one_draft};
use super::types::{Format, Status};
use super::{Store, backup};
use crate::core::books::{Basis, Csv, Method, Payment, summary};
use crate::core::doc::DocKind;
use crate::core::money::Dec;
use rust_decimal::Decimal;

fn store() -> (tempfile::TempDir, Store) {
    let t = tempfile::tempdir().unwrap();
    let s = Store::open(t.path()).unwrap();
    s.save_profile(&sample::profile()).unwrap();
    (t, s)
}
fn pay(id: &str, a: &str, method: Method) -> Payment {
    Payment {
        document_id: id.into(),
        date: super::today().to_string(),
        amount: Dec(crate::core::money::parse(a).unwrap()),
        method,
        ..Payment::default()
    }
}

#[test]
fn numbers_have_no_gaps_even_after_failures() {
    let (_t, s) = store();
    let year = super::today().year();
    let bad = one_draft(&s, "100");
    let f = s.full(&bad).unwrap();
    let mut d = f.document.clone();
    d.buyer.address.country.clear();
    s.save_draft(&bad, d, "", f.format).unwrap();
    for i in 1..=3 {
        assert!(s.issue(&bad, false).is_err(), "no buyer country");
        let no = s.issue(&one_draft(&s, "100"), false).unwrap();
        assert_eq!(no, format!("RE-{year}-{i:04}"));
    }
    s.save_draft(&bad, f.document, "", f.format).unwrap();
    assert_eq!(s.issue(&bad, false).unwrap(), format!("RE-{year}-0004"));
    assert_eq!(
        s.peek_number(DocKind::Deposit, super::today()).unwrap(),
        format!("RE-{year}-0005")
    );
    assert!(s.verify().unwrap().problems.is_empty());
}

#[test]
fn a_switcher_can_continue_their_old_numbers() {
    let (_t, s) = store();
    let mut p = s.profile().unwrap();
    p.numbering.invoice_start = 118;
    s.save_profile(&p).unwrap();
    assert!(
        s.issue(&one_draft(&s, "1"), false)
            .unwrap()
            .ends_with("-0118")
    );
    p.numbering.invoice_start = 5;
    s.save_profile(&p).unwrap();
    assert!(
        s.issue(&one_draft(&s, "1"), false)
            .unwrap()
            .ends_with("-0119"),
        "a running series ignores it"
    );
    assert!(s.verify().unwrap().problems.is_empty());
}

#[test]
fn issued_documents_are_locked_in_the_database_itself() {
    let (_t, s) = store();
    let id = one_draft(&s, "100");
    s.issue(&id, false).unwrap();
    let f = s.full(&id).unwrap();
    assert!(
        s.save_draft(&id, f.document.clone(), "", f.format)
            .unwrap_err()
            .message
            .contains("credit note")
    );
    assert!(s.delete_draft(&id).is_err());
    assert!(s.issue(&id, false).is_err());
    for sql in [
        "UPDATE documents SET gross='1'",
        "DELETE FROM documents",
        "UPDATE log SET at='x'",
        "DELETE FROM log",
    ] {
        assert!(s.conn.execute(sql, []).is_err(), "{sql}");
    }
    // Changing the letterhead later leaves issued ones as they were.
    let mut p = s.profile().unwrap();
    p.seller.name = "Someone Else".into();
    s.save_profile(&p).unwrap();
    assert_eq!(
        s.full(&id).unwrap().document.seller.name,
        "Atelier Morgenrot"
    );
}

#[test]
fn tampering_behind_the_apps_back_is_found() {
    let (_t, s) = store();
    let a = one_draft(&s, "100");
    let b = one_draft(&s, "200");
    let (na, nb) = (s.issue(&a, false).unwrap(), s.issue(&b, false).unwrap());
    let sha: String = s
        .conn
        .query_row("SELECT pdf_sha FROM documents WHERE id=?1", [&a], |r| {
            r.get(0)
        })
        .unwrap();
    std::fs::write(s.file_path(&sha), b"%PDF other").unwrap();
    assert!(s.pdf(&a).unwrap_err().message.contains("changed"));
    s.conn
        .execute_batch("DROP TRIGGER issued_no_update; DROP TRIGGER issued_no_delete;")
        .unwrap();
    s.conn
        .execute(
            "UPDATE documents SET body=replace(body,'200','20') WHERE id=?1",
            [&b],
        )
        .unwrap();
    let p = s.verify().unwrap().problems;
    assert!(
        p.iter()
            .any(|p| p.subject == na && p.text.contains("PDF was changed")),
        "{p:?}"
    );
    assert!(
        p.iter()
            .any(|p| p.subject == nb && p.text.contains("content differs")),
        "{p:?}"
    );
    s.conn
        .execute("DELETE FROM documents WHERE id=?1", [&b])
        .unwrap();
    let p = s.verify().unwrap().problems;
    assert!(p.iter().any(|p| p.subject == nb && p.text.contains("gone")));
    assert!(
        p.iter()
            .any(|p| p.subject == nb && p.text.contains("given out"))
    );
    s.conn
        .execute_batch("DROP TRIGGER log_no_update; UPDATE log SET facts='{}' WHERE seq=1;")
        .unwrap();
    assert!(s.verify().unwrap().problems[0].subject.contains("entry 1"));
}

#[test]
fn payments_credit_notes_and_refunds() {
    let (_t, s) = store();
    let id = one_draft(&s, "100");
    s.issue(&id, false).unwrap();
    assert!(s.add_payment(pay(&id, "119.01", Method::Transfer)).is_err());
    assert!(s.add_payment(pay(&id, "0", Method::Transfer)).is_err());
    let p = s.add_payment(pay(&id, "116.62", Method::Transfer)).unwrap();
    s.add_payment(pay(&id, "2.38", Method::Discount)).unwrap();
    assert_eq!(s.full(&id).unwrap().row.status, Status::Paid);
    s.remove_payment(&p.id).unwrap();
    assert_eq!(s.full(&id).unwrap().row.open.0, Decimal::new(11662, 2));
    s.add_payment(p).unwrap();

    // Crediting a paid invoice means money goes back.
    let n = s.credit_note(&id).unwrap();
    s.issue(&n, false).unwrap();
    assert_eq!(s.full(&id).unwrap().row.status, Status::Credited);
    let note = s.full(&n).unwrap().row;
    assert_eq!(
        (note.status, note.open.0),
        (Status::Open, Decimal::new(11900, 2))
    );
    s.add_payment(pay(&n, "119", Method::Transfer)).unwrap();
    assert_eq!(s.full(&n).unwrap().row.status, Status::Settled);
    // Nothing is left to credit.
    let again = s.credit_note(&id).unwrap();
    assert!(
        s.issue(&again, false)
            .unwrap_err()
            .message
            .contains("larger than what is left")
    );
    assert!(s.verify().unwrap().problems.is_empty());
}

#[test]
fn a_deposit_is_deducted_once() {
    let (_t, s) = store();
    let id = one_draft(&s, "1000");
    let mut f = s.full(&id).unwrap();
    f.document.kind = DocKind::Quote;
    let q = s.new_draft(f.document, "", Format::Hybrid, "").unwrap();
    assert!(s.invoice_from_quote(&q).is_err(), "quote not sent yet");
    s.send_quote(&q).unwrap();
    let half = Dec(Decimal::from(50));
    let dep = s
        .deposit_from_quote(&q, crate::core::derive::Share::Percent(half))
        .unwrap();
    s.issue(&dep, false).unwrap();
    let (a, b) = (
        s.invoice_from_quote(&q).unwrap(),
        s.invoice_from_quote(&q).unwrap(),
    );
    s.issue(&a, false).unwrap();
    assert_eq!(s.full(&a).unwrap().totals.gross.0, Decimal::new(59500, 2));
    assert!(
        s.issue(&b, false)
            .unwrap_err()
            .message
            .contains("already deducted")
    );
    let r = s.full(&a).unwrap().related;
    assert!(
        r.iter().any(|r| r.id == dep)
            && r.iter().any(|r| r.id == q && r.status == Status::Accepted)
    );
}

#[test]
fn drafts_come_back_after_delete() {
    let (_t, s) = store();
    let id = one_draft(&s, "10");
    s.delete_draft(&id).unwrap();
    assert!(s.full(&id).is_err());
    s.restore_draft(&id).unwrap();
    assert!(s.full(&id).is_ok());
}

#[test]
fn the_sample_is_sound_and_survives_a_backup() {
    let t = tempfile::tempdir().unwrap();
    let s = Store::open(&t.path().join("a")).unwrap();
    sample::fill(&s).unwrap();
    let v = s.verify().unwrap();
    assert!(v.problems.is_empty(), "{:?}", v.problems);
    assert!(v.documents > 12);
    let rows = s.rows().unwrap();
    for want in [
        Status::Draft,
        Status::Open,
        Status::Overdue,
        Status::Paid,
        Status::Credited,
        Status::Sent,
    ] {
        assert!(rows.iter().any(|r| r.status == want), "{want:?}");
    }
    let rec = s.received().unwrap();
    assert_eq!(rec.len(), 2);
    assert!(rec.iter().any(|r| r.report.errors == 0) && rec.iter().any(|r| r.report.errors >= 2));

    let zip = t.path().join("all.zip");
    s.export_all(&zip, Csv { continental: true }).unwrap();
    let b = t.path().join("b");
    backup::unpack(&zip, &b).unwrap();
    let back = Store::open(&b).unwrap();
    assert_eq!(back.verify().unwrap(), v);
    assert_eq!(back.rows().unwrap(), rows);
    std::fs::write(&zip, b"no zip").unwrap();
    assert!(backup::unpack(&zip, &t.path().join("c")).is_err());

    let books = s.booked().unwrap();
    let year = |y: i16| jiff::civil::date(y, 1, 1);
    let sum = summary(&books, &[], year(2000), year(2100), Basis::Issued);
    let ledger: Decimal = rows
        .iter()
        .filter(|r| r.kind.is_fiscal() && r.status != Status::Draft)
        .map(|r| r.home_gross.0 * r.kind.sign())
        .sum();
    assert_eq!(
        sum.net.0 + sum.output_vat.0,
        ledger,
        "reports and ledger agree"
    );
}

#[test]
fn receiving_the_same_or_a_plain_file() {
    let (_t, s) = store();
    let d = s.full(&one_draft(&s, "5")).unwrap().document;
    let mut n = d.clone();
    n.number = "X1".into();
    let xml = super::documents::xml_of(&n, Format::Hybrid);
    let a = s.receive("a.xml", xml.as_bytes()).unwrap();
    let b = s.receive("b.xml", xml.as_bytes()).unwrap();
    assert_eq!(a.received.id, b.received.id);
    let utf16: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain(
            xml.replace("UTF-8", "UTF-16")
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        )
        .collect();
    assert_eq!(
        s.receive("c.xml", &utf16).unwrap().received.invoice,
        a.received.invoice
    );
    let plain = super::documents::paper(&d, &Default::default(), false).unwrap();
    assert!(
        s.receive("p.pdf", &plain)
            .unwrap_err()
            .message
            .contains("ordinary PDF")
    );
    assert!(s.receive("j.xml", b"hello").is_err());
    assert!(s.receive("e.xml", b"").is_err());
}

#[test]
fn recurring_plans_make_drafts_once() {
    let (_t, s) = store();
    let doc = s.full(&one_draft(&s, "50")).unwrap().document;
    let start = super::today()
        .first_of_month()
        .saturating_sub(jiff::ToSpan::months(2));
    s.put(super::types::Recurring {
        name: "Care".into(),
        document: doc,
        start: start.to_string(),
        ..Default::default()
    })
    .unwrap();
    let made = s.run_recurring().unwrap();
    assert_eq!(made.len(), 3);
    assert!(s.run_recurring().unwrap().is_empty());
    let f = s.full(&made[0]).unwrap();
    assert_eq!(
        (f.row.status, f.document.period_start),
        (Status::Draft, start.to_string())
    );
}

mod month {
    use super::super::bank::{Booking, LineState, ShareIn};
    use super::super::closing::PointKind;
    use super::super::receipts::Receipt;
    use super::*;
    use crate::core::books::{Csv, Expense, Purchase};
    use crate::core::money::parse;
    use crate::db::today;
    use jiff::ToSpan;
    use std::io::Read;

    fn dec(s: &str) -> Dec {
        Dec(parse(s).unwrap())
    }

    /// Rows of date, name, purpose and amount as a CSV a bank could have written.
    fn csv(rows: &[(&str, &str, &str, &str)]) -> Vec<u8> {
        let mut t = String::from(
            "Buchungstag;Name Zahlungsbeteiligter;IBAN Zahlungsbeteiligter;Verwendungszweck;Betrag;Waehrung\n",
        );
        for (d, n, p, a) in rows {
            t.push_str(&format!("{d};{n};;{p};{};EUR\n", a.replace('.', ",")));
        }
        t.into_bytes()
    }

    fn books() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let st = Store::open(dir.path()).unwrap();
        st.save_profile(&crate::db::sample::profile()).unwrap();
        (dir, st)
    }
    fn issued(st: &Store, net: &str) -> (String, String) {
        let id = crate::db::sample::one_draft(st, net);
        let no = st.issue(&id, false).unwrap();
        (id, no)
    }

    #[test]
    fn a_statement_pays_its_invoices_once_and_undo_puts_everything_back() {
        let (_d, st) = books();
        let day = today().to_string();
        let (a, no_a) = issued(&st, "100");
        let (_, no_b) = issued(&st, "200");
        let file = csv(&[
            (
                &day,
                "KRANICH FEDER VERLAG",
                &format!("Rechnung {no_a}"),
                "119.00",
            ),
            (&day, "Kranich & Feder", &format!("{no_b} Rate"), "38.00"),
            (&day, "Cloudbox", "Abo", "-59.90"),
        ]);
        let s = st.add_statements("nov.csv", &file).unwrap();
        assert_eq!((s[0].added, s[0].known), (3, 0));
        // The same movements again, in a longer download.
        let more = csv(&[
            (
                &day,
                "KRANICH FEDER VERLAG",
                &format!("Rechnung {no_a}"),
                "119.00",
            ),
            (&day, "Kranich & Feder", &format!("{no_b} Rate"), "38.00"),
            (&day, "Cloudbox", "Abo", "-59.90"),
            (&day, "Cloudbox", "Abo", "-59.90"),
        ]);
        let s = st.add_statements("nov2.csv", &more).unwrap();
        assert_eq!(
            (s[0].added, s[0].known),
            (1, 3),
            "only the second fee is new"
        );

        let done = st.book_sure().unwrap();
        assert_eq!(done.len(), 1, "a part payment is not sure");
        assert_eq!(st.full(&a).unwrap().row.status, Status::Paid);
        let v = st.bank().unwrap();
        assert_eq!(
            v.rows
                .iter()
                .filter(|r| r.state == LineState::Booked)
                .count(),
            1
        );
        // A payment taken back on the invoice opens the movement again.
        let p = st.payments(&a).unwrap().remove(0);
        st.remove_payment(&p.id).unwrap();
        assert!(
            st.bank()
                .unwrap()
                .rows
                .iter()
                .all(|r| r.state == LineState::Open)
        );
        let done = st.book_sure().unwrap();
        st.unbook(&done).unwrap();
        assert!(st.payments(&a).unwrap().is_empty());
        assert!(st.verify().unwrap().problems.is_empty());
    }

    #[test]
    fn a_payment_typed_in_before_is_linked_not_doubled() {
        let (_d, st) = books();
        let day = today().to_string();
        let (a, no) = issued(&st, "100");
        st.add_payment(crate::core::books::Payment {
            document_id: a.clone(),
            date: day.clone(),
            amount: dec("119"),
            ..Default::default()
        })
        .unwrap();
        st.add_statements("x.csv", &csv(&[(&day, "KRANICH", &no, "119.00")]))
            .unwrap();
        let done = st.book_sure().unwrap();
        assert_eq!(done.len(), 1);
        assert_eq!(st.payments(&a).unwrap().len(), 1);
        st.unbook(&done).unwrap();
        assert_eq!(
            st.payments(&a).unwrap().len(),
            1,
            "undo keeps what was typed"
        );
        assert_eq!(st.bank().unwrap().rows[0].state, LineState::Open);
    }

    #[test]
    fn a_long_statement_is_matched_and_booked_in_reasonable_time() {
        let (_d, st) = books();
        let base = today();
        let mut rows = vec![];
        let tx = st.conn.unchecked_transaction().unwrap();
        for i in 0..1500 {
            let d = base.saturating_sub((i / 5).days()).to_string();
            st.put(Expense {
                date: d.clone(),
                supplier: format!("Lieferant {i}"),
                reference: format!("L-{i:05}"),
                net: dec(&format!("{}.17", 10 + i)),
                ..Expense::default()
            })
            .unwrap();
            rows.push((
                d,
                format!("LIEFERANT {i}"),
                format!("L-{i:05}"),
                format!("-{}.17", 10 + i),
            ));
        }
        tx.commit().unwrap();
        let file = csv(&rows
            .iter()
            .map(|r| (r.0.as_str(), r.1.as_str(), r.2.as_str(), r.3.as_str()))
            .collect::<Vec<_>>());
        let t = std::time::Instant::now();
        st.add_statements("long.csv", &file).unwrap();
        let added = t.elapsed();
        let t = std::time::Instant::now();
        let v = st.bank().unwrap();
        let shown = t.elapsed();
        assert!(
            v.rows
                .iter()
                .all(|r| r.suggestion.as_ref().is_some_and(|s| s.sure))
        );
        let t = std::time::Instant::now();
        assert_eq!(st.book_sure().unwrap().len(), 1500);
        println!(
            "1,500 movements: added {added:?}, matched {shown:?}, booked {:?}",
            t.elapsed()
        );
        assert!(t.elapsed().as_secs() < 60);
    }

    #[test]
    fn booking_refuses_what_cannot_be() {
        let (_d, st) = books();
        let day = today().to_string();
        let (a, _) = issued(&st, "100");
        st.add_statements(
            "x.csv",
            &csv(&[(&day, "A", "x", "50.00"), (&day, "B", "y", "-50.00")]),
        )
        .unwrap();
        let v = st.bank().unwrap();
        let id = |sign: bool| {
            v.rows
                .iter()
                .find(|r| r.rest.0.is_sign_negative() == sign)
                .unwrap()
                .line
                .id
                .clone()
        };
        let pay = |amount: &str| Booking::Payments {
            shares: vec![ShareIn {
                document_id: a.clone(),
                amount: dec(amount),
                discount: dec("0"),
            }],
        };
        assert!(st.book(&id(false), pay("60")).is_err(), "more than came in");
        assert!(
            st.book(&id(true), pay("50")).is_err(),
            "money that went out"
        );
        assert!(
            st.payments(&a).unwrap().is_empty(),
            "nothing is left half done"
        );
        st.book(&id(false), pay("50")).unwrap();
        assert!(st.book(&id(false), pay("1")).is_err(), "explained already");
        st.book(
            &id(true),
            Booking::Aside {
                reason: "Private".into(),
            },
        )
        .unwrap();
        let v = st.bank().unwrap();
        assert!(v.rows.iter().all(|r| r.state != LineState::Open));
        // Refused while a payment hangs on it, allowed after undo, and it can come back.
        let s = v.statements[0].id.clone();
        assert!(st.remove_statement(&s).is_err());
        st.unbook(&[id(false)]).unwrap();
        let gone = st.remove_statement(&s).unwrap();
        assert!(st.bank().unwrap().rows.is_empty());
        st.restore_records(&gone).unwrap();
        assert_eq!(st.bank().unwrap().rows.len(), 2);
    }

    #[test]
    fn receipts_become_expenses_and_fall_back_into_the_tray() {
        let (_d, st) = books();
        let day = today();
        let words = format!(
            "Telekontor GmbH\nRechnungsnummer 4471-10\nDatum {}\nNetto 42,01\nMwSt 19 % 7,98\nGesamtbetrag 49,99 EUR",
            day.strftime("%d.%m.%Y")
        );
        let png = b"\x89PNG\r\n\x1a\nnot really";
        let r = st
            .take_receipt("a.png", png, Some(&words))
            .unwrap()
            .unwrap();
        assert_eq!(r.guess.vat, dec("7.98"));
        assert!(
            st.take_receipt("b.png", png, Some(&words))
                .unwrap()
                .is_none()
        );
        st.add_statements(
            "x.csv",
            &csv(&[(&day.to_string(), "TELEKONTOR", "Kd 12", "-49.99")]),
        )
        .unwrap();
        let done = st.book_sure().unwrap();
        assert_eq!(done.len(), 1);
        let e = st.all::<Expense>().unwrap().remove(0);
        assert_eq!((e.net, e.vat), (dec("42.01"), dec("7.98")));
        assert_eq!(e.receipt, r.file);
        assert!(st.waiting().unwrap().is_empty());
        st.unbook(&done).unwrap();
        assert!(st.all::<Expense>().unwrap().is_empty());
        assert_eq!(st.waiting().unwrap().len(), 1);

        // Booked from habit first, the receipt found later.
        let e = st
            .put(Expense {
                date: day.to_string(),
                supplier: "TELEKONTOR".into(),
                net: dec("42.01"),
                vat: dec("7.98"),
                ..Expense::default()
            })
            .unwrap();
        let w = st.waiting_with_expense().unwrap().remove(0);
        assert_eq!(w.expense_id, e.id);
        st.attach(&r.id, &e.id).unwrap();
        assert_eq!(
            st.one::<Expense>(&e.id).unwrap().unwrap().reference,
            "4471-10"
        );
        st.detach(&r.id).unwrap();
        assert!(
            st.one::<Receipt>(&r.id)
                .unwrap()
                .unwrap()
                .expense_id
                .is_empty()
        );
    }

    #[test]
    fn closing_a_month_and_handing_it_over() {
        let (d, st) = books();
        let day = today().to_string();
        let id = today().strftime("%Y-%m").to_string();
        let (_, no) = issued(&st, "100");
        st.put(Expense {
            date: day.clone(),
            supplier: "Cloudbox / Ltd: \"x\"".into(),
            net: dec("59.90"),
            vat_rate: dec("19"),
            purchase: Purchase::EuService,
            ..Expense::default()
        })
        .unwrap();
        let file = csv(&[
            (&day, "KRANICH FEDER VERLAG", &no, "119.00"),
            (&day, "=Someone", "?", "-5.00"),
        ]);
        st.add_statements("nov.csv", &file).unwrap();
        st.book_sure().unwrap();
        let c = st.closing(&id).unwrap();
        assert_eq!((c.movements, c.explained), (2, 1));
        assert_eq!(c.sheet.payable, dec("19.00"));
        let open = |k: PointKind| {
            c.points
                .iter()
                .find(|p| p.kind == k)
                .map_or(0, |p| p.items.len())
        };
        assert_eq!(open(PointKind::Movements), 1);
        assert_eq!(open(PointKind::NoReceipt), 1);
        assert_eq!(
            open(PointKind::Statements),
            usize::from(today().day() > 5),
            "the statement begins today, later than the month"
        );

        st.mark_filed(&id, true).unwrap();
        assert!(st.closing(&id).unwrap().changes.is_empty());
        issued(&st, "10");
        let c = st.closing(&id).unwrap();
        assert_eq!(c.changes.len(), 2, "box 81 and box 83");

        let to = d.path().join("out.zip");
        let h = st.hand_over(&id, &to, Csv { continental: true }).unwrap();
        assert_eq!((h.invoices, h.statements), (2, 1));
        let mut z = zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap();
        let names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
        for want in [
            "Bank/nov.csv",
            "Lists/Bank movements with their documents.csv",
            "Lists/VAT return by box.csv",
        ] {
            assert!(names.iter().any(|n| n == want), "{want} in {names:?}");
        }
        assert!(names.iter().any(|n| n.contains(&no) && n.ends_with(".pdf")));
        let mut t = String::new();
        z.by_name("Lists/Bank movements with their documents.csv")
            .unwrap()
            .read_to_string(&mut t)
            .unwrap();
        assert!(t.contains(&no) && t.contains("'=Someone"), "{t}");
        let mut pdf = vec![];
        z.by_name(&format!("Overview {id}.pdf"))
            .unwrap()
            .read_to_end(&mut pdf)
            .unwrap();
        let text = crate::ocr::text_of(&pdf).unwrap();
        assert!(text.contains("Cloudbox"), "{text}");
        if let Ok(p) = std::env::var("BILLWRIGHT_KEEP") {
            std::fs::write(p, pdf).unwrap();
        }
    }
}

#[test]
fn any_invoice_file_can_be_written_again() {
    let (_t, s) = store();
    sample::fill(&s).unwrap();
    let mut seen = 0;
    for r in s.received().unwrap() {
        let e = &r.received.invoice;
        let Ok((d, look)) = crate::core::rewrite::rewrite(e, crate::core::doc::Document::default())
        else {
            continue;
        };
        seen += 1;
        let gross = crate::core::doc::totals(&d).gross.0;
        let theirs = e
            .totals
            .as_ref()
            .and_then(|t| crate::core::money::parse(t.gross.as_deref()?));
        assert!(
            Some(gross) == theirs || !look.is_empty(),
            "{gross} {theirs:?}"
        );
        let id = s.new_draft(d, "", Format::Hybrid, "").unwrap();
        s.delete_draft(&id).unwrap();
    }
    assert!(seen > 0);
}

#[test]
fn the_sample_shows_what_the_bank_screen_can_do() {
    use super::bank::LineState;
    let (_t, s) = store();
    sample::fill(&s).unwrap();
    let v = s.bank().unwrap();
    for r in &v.rows {
        println!(
            "{} {:?} {} {} -> {:?}",
            r.line.entry.date, r.state, r.line.entry.name, r.rest.0, r.suggestion
        );
    }
    assert!(v.gaps.is_empty(), "{:?}", v.gaps);
    assert!(v.statements.iter().all(|s| s.adds_up == Some(true)));
    let open: Vec<_> = v
        .rows
        .iter()
        .filter(|r| r.state == LineState::Open)
        .collect();
    assert_eq!(open.len(), 10);
    let sure = open
        .iter()
        .filter(|r| r.suggestion.as_ref().is_some_and(|s| s.sure))
        .count();
    let none = open.iter().filter(|r| r.suggestion.is_none()).count();
    assert!(sure >= 5, "{sure}");
    assert_eq!(none, 1, "the petrol station has no paper");
}

#[test]
fn books_written_by_the_first_version_still_open() {
    use crate::core::books::{Expense, Purchase};
    use crate::core::vat::Filing;
    use crate::db::types::Profile;
    let strip = |mut v: serde_json::Value, keys: &[&str]| {
        for k in keys {
            assert!(v.as_object_mut().unwrap().remove(*k).is_some(), "{k}");
        }
        v
    };
    let old = strip(
        serde_json::to_value(sample::profile()).unwrap(),
        &["filing", "extended"],
    );
    let p: Profile = serde_json::from_value(old).unwrap();
    assert_eq!(p.filing, Filing::default());
    let old = strip(
        serde_json::to_value(Expense::default()).unwrap(),
        &["purchase"],
    );
    let e: Expense = serde_json::from_value(old).unwrap();
    assert_eq!(e.purchase, Purchase::Normal);
}

/// Damaged and hostile files: cut off, bytes changed, repeated. Nothing may crash.
#[test]
fn damaged_files_never_crash_a_reader() {
    let mt = b":20:X\r\n:25:10020030/123\r\n:60F:C261101EUR100,00\r\n:61:2611021102C10,00NTRF//X\r\n:86:166?00GUT?20RE-1?32NAME\r\n:62F:C261102EUR110,00\r\n-";
    let camt = br#"<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.08"><BkToCstmrStmt><Stmt><Acct><Id><IBAN>DE1</IBAN></Id><Ccy>EUR</Ccy></Acct><Ntry><Amt Ccy="EUR">1.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><BookgDt><Dt>2026-11-02</Dt></BookgDt></Ntry></Stmt></BkToCstmrStmt></Document>"#;
    let csv = b"Buchungstag;Name;Verwendungszweck;Betrag;Waehrung\n01.11.2026;A;b;-1,00;EUR\n";
    let vcf = b"BEGIN:VCARD\nFN:A\nORG:B\\;c;d\nADR:;;x;y;;z;DE\nEND:VCARD\n";
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n.max(1) as u64) as usize
    };
    for file in [&mt[..], &camt[..], &csv[..], &vcf[..]] {
        for _ in 0..1500 {
            let mut b = file.to_vec();
            for _ in 0..=next(6) {
                let at = next(b.len());
                match next(4) {
                    0 => b[at] = next(256) as u8,
                    1 => b.truncate(at.max(1)),
                    2 => {
                        let part = b[at..].to_vec();
                        b.extend(part);
                    }
                    _ => {
                        b.remove(at);
                        if b.is_empty() {
                            b.push(b' ');
                        }
                    }
                }
            }
            let _ = crate::core::bank::read(&b);
            let _ = crate::core::people::read(&b, "DE");
            let text = String::from_utf8_lossy(&b);
            let _ = crate::core::receipt::read(&text, "Me", &[], super::today());
        }
    }
}

fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, bytes) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap().into_inner()
}

#[test]
fn a_zip_that_grows_too_large_is_refused() {
    let big = vec![b' '; 130 << 20];
    let z = zipped(&[("statement.csv", &big)]);
    assert!(z.len() < 1 << 20, "the zip itself is small");
    let e = crate::core::bank::read(&z).unwrap_err();
    assert!(e.contains("too large"), "{e}");
}

/// Run on a small stack, as the app's worker threads have, so a deep file would show.
#[test]
fn deeply_nested_xml_is_no_danger() {
    let run = || {
        let n = 200_000;
        let deep = format!(
            "<Document>{}{}</Document>",
            "<a>".repeat(n),
            "</a>".repeat(n)
        );
        assert!(crate::core::bank::read(deep.as_bytes()).is_err());
        assert!(crate::core::einvoice::read::parse(&deep).is_err());
        let open = format!("<Invoice>{}", "<a>".repeat(n));
        assert!(crate::core::einvoice::read::parse(&open).is_err());
    };
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_backup_cannot_write_outside_its_folder() {
    let (t, s) = store();
    let good = t.path().join("good.zip");
    s.export_all(&good, Csv { continental: true }).unwrap();
    let mut z = zip::ZipArchive::new(std::fs::File::open(&good).unwrap()).unwrap();
    let mut db = vec![];
    std::io::Read::read_to_end(&mut z.by_name(super::DB_FILE).unwrap(), &mut db).unwrap();
    let bad = t.path().join("bad.zip");
    let names = [
        "../escaped.txt",
        "files/../../escaped.txt",
        "files/note.exe",
    ];
    let mut files: Vec<(&str, &[u8])> = vec![(super::DB_FILE, &db)];
    files.extend(names.iter().map(|n| (*n, &b"x"[..])));
    std::fs::write(&bad, zipped(&files)).unwrap();
    let into = t.path().join("deep/into");
    backup::unpack(&bad, &into).unwrap();
    assert!(!t.path().join("escaped.txt").exists());
    assert!(!t.path().join("deep/escaped.txt").exists());
    assert!(!into.join("files/note.exe").exists());
}
