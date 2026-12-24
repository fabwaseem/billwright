// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Words printed on documents, in the three document languages.

use super::doc::{DocKind, Document, Lang, Treatment};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum W {
    Quote,
    Invoice,
    Deposit,
    CreditNote,
    Draft,
    Number,
    Date,
    Due,
    ValidUntil,
    Delivered,
    Period,
    YourReference,
    Order,
    Contract,
    VatId,
    TaxNumber,
    Registration,
    BillTo,
    Description,
    Quantity,
    Price,
    Vat,
    Amount,
    Discount,
    Subtotal,
    Net,
    VatOn,
    Total,
    TotalDue,
    CreditTotal,
    Payment,
    Account,
    ScanToPay,
    Refers,
    Page,
    Skonto,
    HomeVat,
    Bank,
    Phone,
    Email,
    Of,
}

pub fn w(k: W, l: Lang) -> &'static str {
    let (en, de, fr) = match k {
        W::Quote => ("Quote", "Angebot", "Devis"),
        W::Invoice => ("Invoice", "Rechnung", "Facture"),
        W::Deposit => ("Deposit invoice", "Abschlagsrechnung", "Facture d’acompte"),
        W::CreditNote => ("Credit note", "Rechnungskorrektur", "Avoir"),
        W::Draft => ("Draft", "Entwurf", "Brouillon"),
        W::Number => ("Number", "Nummer", "Numéro"),
        W::Date => ("Date", "Datum", "Date"),
        W::Due => ("Due", "Fällig am", "Échéance"),
        W::ValidUntil => ("Valid until", "Gültig bis", "Valable jusqu’au"),
        W::Delivered => ("Supplied on", "Leistungsdatum", "Date de prestation"),
        W::Period => ("Period", "Leistungszeitraum", "Période"),
        W::YourReference => ("Your reference", "Ihr Zeichen", "Votre référence"),
        W::Order => ("Order", "Bestellnummer", "Commande"),
        W::Contract => ("Contract", "Vertrag", "Contrat"),
        W::VatId => ("VAT ID", "USt-IdNr.", "N° TVA"),
        W::TaxNumber => ("Tax number", "Steuernummer", "N° fiscal"),
        W::Registration => ("Registration", "Register", "Immatriculation"),
        W::BillTo => ("To", "An", "À"),
        W::Description => ("Description", "Bezeichnung", "Désignation"),
        W::Quantity => ("Quantity", "Menge", "Quantité"),
        W::Price => ("Unit price", "Einzelpreis", "Prix unitaire"),
        W::Vat => ("VAT", "USt.", "TVA"),
        W::Amount => ("Amount", "Betrag", "Montant"),
        W::Discount => ("Discount", "Rabatt", "Remise"),
        W::Subtotal => ("Subtotal", "Zwischensumme", "Sous-total"),
        W::Net => ("Total without VAT", "Nettobetrag", "Total HT"),
        W::VatOn => ("on", "auf", "sur"),
        W::Total => ("Total", "Gesamtbetrag", "Total TTC"),
        W::TotalDue => ("Amount due", "Zu zahlen", "Net à payer"),
        W::CreditTotal => ("Credited to you", "Gutschriftbetrag", "Montant de l’avoir"),
        W::Payment => ("Payment", "Zahlung", "Règlement"),
        W::Account => ("Account", "Konto", "Compte"),
        W::ScanToPay => ("Scan to pay", "Zum Bezahlen scannen", "Scanner pour payer"),
        W::Refers => ("Refers to", "Bezieht sich auf", "Se rapporte à"),
        W::Page => ("Page", "Seite", "Page"),
        W::Skonto => (
            "discount if paid within",
            "Skonto bei Zahlung innerhalb von",
            "d’escompte pour paiement sous",
        ),
        W::HomeVat => ("VAT in", "Umsatzsteuer in", "TVA en"),
        W::Bank => ("Bank", "Bank", "Banque"),
        W::Phone => ("Phone", "Telefon", "Tél."),
        W::Email => ("E-mail", "E-Mail", "E-mail"),
        W::Of => ("of", "von", "sur"),
    };
    match l {
        Lang::En => en,
        Lang::De => de,
        Lang::Fr => fr,
    }
}

const ALL: [W; 41] = [
    W::Quote,
    W::Invoice,
    W::Deposit,
    W::CreditNote,
    W::Draft,
    W::Number,
    W::Date,
    W::Due,
    W::ValidUntil,
    W::Delivered,
    W::Period,
    W::YourReference,
    W::Order,
    W::Contract,
    W::VatId,
    W::TaxNumber,
    W::Registration,
    W::BillTo,
    W::Description,
    W::Quantity,
    W::Price,
    W::Vat,
    W::Amount,
    W::Discount,
    W::Subtotal,
    W::Net,
    W::VatOn,
    W::Total,
    W::TotalDue,
    W::CreditTotal,
    W::Payment,
    W::Account,
    W::ScanToPay,
    W::Refers,
    W::Page,
    W::Skonto,
    W::HomeVat,
    W::Bank,
    W::Phone,
    W::Email,
    W::Of,
];
pub const UNITS: [&str; 13] = [
    "C62", "HUR", "DAY", "MIN", "WEE", "MON", "ANN", "LS", "KGM", "MTR", "MTK", "KMT", "LTR",
];

/// Every word of one language by name, plus `unit:HUR` and `units:HUR`, so the page on
/// screen reads exactly like the printed one.
pub fn words(l: Lang) -> std::collections::HashMap<String, String> {
    let mut m: std::collections::HashMap<String, String> = ALL
        .iter()
        .map(|k| (format!("{k:?}"), w(*k, l).to_string()))
        .collect();
    m.insert("Days".into(), days(l).into());
    for u in UNITS {
        m.insert(format!("unit:{u}"), unit(u, l, true));
        m.insert(format!("units:{u}"), unit(u, l, false));
    }
    m
}

pub fn title(kind: DocKind, l: Lang) -> &'static str {
    w(
        match kind {
            DocKind::Quote => W::Quote,
            DocKind::Invoice => W::Invoice,
            DocKind::Deposit => W::Deposit,
            DocKind::CreditNote => W::CreditNote,
        },
        l,
    )
}

pub fn days(l: Lang) -> &'static str {
    match l {
        Lang::En => "days",
        Lang::De => "Tagen",
        Lang::Fr => "jours",
    }
}

/// Standard wording for a treatment. The user can always write their own.
pub fn standard_reason(t: Treatment, l: Lang, seller_country: &str) -> &'static str {
    match (t, l) {
        (Treatment::Domestic, _) => "",
        (Treatment::SmallBusiness, Lang::De) => {
            "Steuerbefreiung für Kleinunternehmer gemäß § 19 UStG."
        }
        (Treatment::SmallBusiness, Lang::Fr) if seller_country == "FR" => {
            "TVA non applicable, article 293 B du CGI."
        }
        (Treatment::SmallBusiness, Lang::En) if seller_country == "DE" => {
            "VAT exemption for small businesses under § 19 UStG (Germany)."
        }
        (Treatment::SmallBusiness, Lang::En) if seller_country == "FR" => {
            "VAT not applicable, article 293 B of the French tax code."
        }
        (Treatment::SmallBusiness, Lang::En) => "VAT exemption for small businesses.",
        (Treatment::SmallBusiness, Lang::Fr) => "Franchise en base de TVA.",
        (Treatment::ReverseCharge, Lang::En) => {
            "Reverse charge: the customer accounts for the VAT."
        }
        (Treatment::ReverseCharge, Lang::De) => "Steuerschuldnerschaft des Leistungsempfängers.",
        (Treatment::ReverseCharge, Lang::Fr) => "Autoliquidation.",
        (Treatment::IntraEu, Lang::En) => "Intra-Community supply, exempt from VAT.",
        (Treatment::IntraEu, Lang::De) => "Steuerfreie innergemeinschaftliche Lieferung.",
        (Treatment::IntraEu, Lang::Fr) => "Livraison intracommunautaire exonérée de TVA.",
        (Treatment::Export, Lang::En) => "Export outside the EU, exempt from VAT.",
        (Treatment::Export, Lang::De) => "Steuerfreie Ausfuhrlieferung.",
        (Treatment::Export, Lang::Fr) => "Exportation hors UE, exonérée de TVA.",
        (Treatment::Exempt, Lang::En) => "Exempt from VAT.",
        (Treatment::Exempt, Lang::De) => "Umsatzsteuerfreie Leistung.",
        (Treatment::Exempt, Lang::Fr) => "Exonéré de TVA.",
        (Treatment::OutsideScope, Lang::En) => "Not subject to VAT in the seller’s country.",
        (Treatment::OutsideScope, Lang::De) => "Nicht im Inland steuerbare Leistung.",
        (Treatment::OutsideScope, Lang::Fr) => "Opération non soumise à la TVA.",
    }
}

/// The reason that applies to exempt parts of the document.
pub fn reason(d: &Document) -> String {
    let own = d.exemption_reason.trim();
    if !own.is_empty() {
        return own.into();
    }
    let t = match d.treatment {
        Treatment::Domestic if d.lines.iter().any(|l| l.vat_exempt) => Treatment::Exempt,
        t => t,
    };
    standard_reason(t, d.language, &d.seller.address.country).into()
}

pub fn date(iso: &str, l: Lang) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    let [y, m, d] = p[..] else { return iso.into() };
    match l {
        Lang::En => {
            const M: [&str; 12] = [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ];
            let month = m
                .parse::<usize>()
                .ok()
                .and_then(|i| M.get(i.wrapping_sub(1)));
            match month {
                Some(n) => format!("{} {n} {y}", d.trim_start_matches('0')),
                None => iso.into(),
            }
        }
        Lang::De => format!("{d}.{m}.{y}"),
        Lang::Fr => format!("{d}/{m}/{y}"),
    }
}

/// Printed name of the common unit codes. Unknown codes print as they are.
pub fn unit(code: &str, l: Lang, one: bool) -> String {
    let (en, ens, de, des, fr, frs) = match code {
        "C62" | "H87" | "EA" => ("pc", "pcs", "Stk.", "Stk.", "u.", "u."),
        "HUR" => ("hour", "hours", "Std.", "Std.", "h", "h"),
        "DAY" => ("day", "days", "Tag", "Tage", "jour", "jours"),
        "MIN" => ("min", "min", "Min.", "Min.", "min", "min"),
        "WEE" => ("week", "weeks", "Woche", "Wochen", "sem.", "sem."),
        "MON" => ("month", "months", "Monat", "Monate", "mois", "mois"),
        "ANN" => ("year", "years", "Jahr", "Jahre", "an", "ans"),
        "LS" => ("flat", "flat", "psch.", "psch.", "forfait", "forfait"),
        "KGM" => ("kg", "kg", "kg", "kg", "kg", "kg"),
        "MTR" => ("m", "m", "m", "m", "m", "m"),
        "MTK" => ("m²", "m²", "m²", "m²", "m²", "m²"),
        "KMT" => ("km", "km", "km", "km", "km", "km"),
        "LTR" => ("l", "l", "l", "l", "l", "l"),
        other => return other.into(),
    };
    match (l, one) {
        (Lang::En, true) => en,
        (Lang::En, false) => ens,
        (Lang::De, true) => de,
        (Lang::De, false) => des,
        (Lang::Fr, true) => fr,
        (Lang::Fr, false) => frs,
    }
    .into()
}
