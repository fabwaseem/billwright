// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Message drafts for the user's own mail program. Billwright never sends anything.

use super::doc::{DocKind, Document, Lang};
use super::einvoice::rules::{Finding, Severity};
use super::money::format;
use super::wording::date;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

/// `level` 0 sends the document, 1 to 3 are reminders of growing firmness.
pub fn draft(d: &Document, level: u8, open: Decimal, days_late: i32) -> Mail {
    let l = d.language;
    let money = format!("{} {}", format(open, 2, l), d.currency);
    let (no, due, issued) = (&d.number, date(&d.due_date, l), date(&d.issue_date, l));
    let who = d.buyer.contact_name.trim();
    let me = if d.seller.contact_name.trim().is_empty() {
        d.seller.name.trim()
    } else {
        d.seller.contact_name.trim()
    };
    let sign = if me == d.seller.name.trim() {
        me.to_string()
    } else {
        format!("{me}\n{}", d.seller.name.trim())
    };
    let iban = super::iban::pretty(&d.bank.iban);
    let (hello, bye) = match l {
        Lang::En => (
            if who.is_empty() {
                "Hello,".into()
            } else {
                format!("Dear {who},")
            },
            "Kind regards,",
        ),
        Lang::De => (
            if who.is_empty() {
                "Guten Tag,".into()
            } else {
                format!("Guten Tag {who},")
            },
            "Mit freundlichen Grüßen",
        ),
        Lang::Fr => (
            if who.is_empty() {
                "Bonjour,".into()
            } else {
                format!("Bonjour {who},")
            },
            "Cordialement,",
        ),
    };
    let title = super::wording::title(d.kind, l);
    let (subject, text) = match (l, level) {
        (Lang::En, 0) => (
            format!("{title} {no}"),
            match d.kind {
                DocKind::Quote => format!(
                    "Attached is our quote {no} of {issued}. I am happy to answer any questions."
                ),
                DocKind::CreditNote => format!("Attached is credit note {no} of {issued}."),
                _ => format!("Attached is invoice {no} of {issued} for {money}, due on {due}."),
            },
        ),
        (Lang::De, 0) => (
            format!("{title} {no}"),
            match d.kind {
                DocKind::Quote => format!(
                    "anbei erhalten Sie unser Angebot {no} vom {issued}. Bei Fragen melden Sie sich gern."
                ),
                DocKind::CreditNote => {
                    format!("anbei erhalten Sie die Rechnungskorrektur {no} vom {issued}.")
                }
                _ => format!(
                    "anbei erhalten Sie die Rechnung {no} vom {issued} über {money}, zahlbar bis {due}."
                ),
            },
        ),
        (Lang::Fr, 0) => (
            format!("{title} {no}"),
            match d.kind {
                DocKind::Quote => format!(
                    "Veuillez trouver ci-joint notre devis {no} du {issued}. Je reste à votre disposition pour toute question."
                ),
                DocKind::CreditNote => {
                    format!("Veuillez trouver ci-joint l’avoir {no} du {issued}.")
                }
                _ => format!(
                    "Veuillez trouver ci-joint la facture {no} du {issued} d’un montant de {money}, payable au {due}."
                ),
            },
        ),
        (Lang::En, 1) => (
            format!("Reminder: invoice {no}"),
            format!(
                "Invoice {no} of {issued} was due on {due}. {money} is still open. It may simply have slipped through. Could you transfer the amount in the next few days?\n\nIf you have already paid, please ignore this message."
            ),
        ),
        (Lang::En, 2) => (
            format!("Second reminder: invoice {no}"),
            format!(
                "Invoice {no} of {issued} has been due since {due}, {days_late} days ago, and we have not received your payment of {money}. Please transfer it within 7 days, or tell me if something is unclear."
            ),
        ),
        (Lang::En, _) => (
            format!("Final reminder: invoice {no}"),
            format!(
                "Despite earlier reminders, invoice {no} of {issued} is still unpaid {days_late} days after its due date. Please transfer {money} within 7 days. After that we will consider further steps."
            ),
        ),
        (Lang::De, 1) => (
            format!("Zahlungserinnerung: Rechnung {no}"),
            format!(
                "die Rechnung {no} vom {issued} war am {due} fällig. Es sind noch {money} offen. Sicher ist das nur untergegangen. Bitte überweisen Sie den Betrag in den nächsten Tagen.\n\nFalls Sie schon gezahlt haben, ist diese Nachricht gegenstandslos."
            ),
        ),
        (Lang::De, 2) => (
            format!("Zweite Zahlungserinnerung: Rechnung {no}"),
            format!(
                "die Rechnung {no} vom {issued} ist seit dem {due} fällig, also seit {days_late} Tagen, und Ihre Zahlung über {money} ist noch nicht eingegangen. Bitte überweisen Sie den Betrag innerhalb von 7 Tagen oder melden Sie sich, falls etwas unklar ist."
            ),
        ),
        (Lang::De, _) => (
            format!("Letzte Mahnung: Rechnung {no}"),
            format!(
                "trotz unserer Erinnerungen ist die Rechnung {no} vom {issued} {days_late} Tage nach Fälligkeit noch nicht bezahlt. Bitte überweisen Sie {money} innerhalb von 7 Tagen. Danach prüfen wir weitere Schritte."
            ),
        ),
        (Lang::Fr, 1) => (
            format!("Rappel : facture {no}"),
            format!(
                "La facture {no} du {issued} était payable au {due}. Il reste {money} à régler. Il s’agit sans doute d’un oubli. Pourriez-vous effectuer le virement dans les prochains jours ?\n\nSi vous avez déjà payé, merci de ne pas tenir compte de ce message."
            ),
        ),
        (Lang::Fr, 2) => (
            format!("Deuxième rappel : facture {no}"),
            format!(
                "La facture {no} du {issued} est échue depuis le {due}, soit {days_late} jours, et votre paiement de {money} ne nous est pas parvenu. Merci de le régler sous 7 jours ou de me signaler toute question."
            ),
        ),
        (Lang::Fr, _) => (
            format!("Dernier rappel : facture {no}"),
            format!(
                "Malgré nos rappels, la facture {no} du {issued} reste impayée {days_late} jours après son échéance. Merci de régler {money} sous 7 jours. Passé ce délai, nous envisagerons d’autres démarches."
            ),
        ),
    };
    let pay = if level > 0 && !iban.is_empty() {
        format!("\n\nIBAN: {iban}")
    } else {
        String::new()
    };
    Mail {
        to: d.buyer.email.trim().into(),
        subject,
        body: format!("{hello}\n\n{text}{pay}\n\n{bye}\n{sign}"),
    }
}

/// Tells a supplier what is wrong with the e-invoice they sent.
pub fn problems(to: &str, number: &str, findings: &[Finding], me: &str) -> Mail {
    let mut body = format!(
        "Hello,\n\nyour e-invoice {number} has problems that stop us from processing it. Could you send a corrected one?\n\n"
    );
    for f in findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .take(12)
    {
        body.push_str(&format!("- {} ({})\n", f.problem, f.rule));
    }
    body.push_str(&format!("\nThank you,\n{me}"));
    Mail {
        to: to.trim().into(),
        subject: format!("Problem with e-invoice {number}"),
        body,
    }
}

const KEEP: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');
/// Windows passes at most about 2,000 characters to a mail program.
const LONGEST: usize = 2000;

pub fn mailto(m: &Mail) -> Result<String, String> {
    let to = m.to.trim();
    if to
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || "?&#%\"<>,;".contains(c))
        || (!to.is_empty() && to.split('@').filter(|p| !p.is_empty()).count() != 2)
    {
        return Err("The e-mail address does not look right. Correct it and try again.".into());
    }
    let enc = |s: &str| {
        utf8_percent_encode(&s.replace("\r\n", "\n").replace('\n', "\r\n"), KEEP).to_string()
    };
    let to = to.replace('+', "%2B");
    let url = format!(
        "mailto:{to}?subject={}&body={}",
        enc(&m.subject.replace(['\r', '\n'], " ")),
        enc(&m.body)
    );
    if url.len() > LONGEST {
        return Err("This message is too long to hand to the mail program. Shorten it, or copy the text and paste it there.".into());
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(l: Lang) -> Document {
        let mut d = Document {
            number: "RE-2026-0007".into(),
            issue_date: "2026-10-01".into(),
            due_date: "2026-10-15".into(),
            language: l,
            ..Document::default()
        };
        d.buyer.email = "office@example.com".into();
        d.seller.name = "Atelier Muster".into();
        d.bank.iban = "DE89370400440532013000".into();
        d
    }

    #[test]
    fn every_language_and_level_fits_and_names_the_facts() {
        for l in [Lang::En, Lang::De, Lang::Fr] {
            for level in 0..=3 {
                let m = draft(&doc(l), level, Decimal::new(123_450, 2), 20);
                assert!(m.subject.contains("RE-2026-0007") && m.body.contains("RE-2026-0007"));
                assert!(
                    m.body.contains("234") && m.body.contains("EUR"),
                    "{l:?} {level}"
                );
                let url = mailto(&m).unwrap_or_else(|e| panic!("{l:?} {level}: {e}"));
                assert!(url.starts_with("mailto:office@example.com?subject="));
                assert!(!url.contains(' ') && url.contains("%0D%0A"));
            }
        }
    }

    #[test]
    fn nothing_can_be_smuggled_into_the_link() {
        let m = |to: &str| Mail {
            to: to.into(),
            subject: "a&cc=x@y.z".into(),
            body: "b".into(),
        };
        assert!(mailto(&m("a@b.c")).unwrap().contains("a%26cc%3Dx%40y.z"));
        for bad in [
            "a@b.c?bcc=x@y.z",
            "a@b.c,x@y.z",
            "a b@c.d",
            "nobody",
            "a@b@c",
        ] {
            assert!(mailto(&m(bad)).is_err(), "{bad}");
        }
        assert!(
            mailto(&m("")).is_ok(),
            "the user can fill in the address later"
        );
        assert!(
            mailto(&Mail {
                body: "x".repeat(3000),
                ..m("a@b.c")
            })
            .is_err()
        );
    }
}
