// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Client lists from other programs: CSV with whatever column names they use, or vCards.

use super::bank::fold;
use super::doc::{Address, Party};

pub const NOTHING: &str = "No clients were found in this file. Export your contacts as CSV or vCard from the old program and choose that file.";

const MOST: usize = 20_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Col {
    Company,
    Name,
    First,
    Last,
    Extra,
    Street,
    HouseNo,
    Postcode,
    City,
    Region,
    Country,
    Mail,
    Phone,
    VatId,
    TaxNo,
    Contact,
}

const NAMES: &[(Col, &[&str])] = &[
    (
        Col::Company,
        &[
            "FIRMA",
            "FIRMENNAME",
            "UNTERNEHMEN",
            "ORGANISATION",
            "COMPANY",
            "COMPANYNAME",
            "ORGANIZATION",
            "ORGANIZATIONNAME",
            "SOCIETE",
            "RAISONSOCIALE",
            "ENTREPRISE",
            "NAMEFIRMA",
            "NAME1",
        ],
    ),
    (
        Col::Name,
        &[
            "NAME",
            "KUNDE",
            "KUNDENNAME",
            "CLIENT",
            "CLIENTNAME",
            "CUSTOMER",
            "CUSTOMERNAME",
            "FULLNAME",
            "DISPLAYNAME",
            "ANZEIGENAME",
            "KONTAKT",
            "NOM",
            "NOMDUCLIENT",
            "EMPFAENGER",
        ],
    ),
    (Col::First, &["VORNAME", "FIRSTNAME", "GIVENNAME", "PRENOM"]),
    (
        Col::Last,
        &[
            "NACHNAME",
            "LASTNAME",
            "FAMILYNAME",
            "SURNAME",
            "FAMILIENNAME",
            "NOMDEFAMILLE",
        ],
    ),
    (
        Col::Extra,
        &[
            "ADRESSZUSATZ",
            "ADDRESSLINE2",
            "ADDRESS2",
            "ZUSATZ",
            "NAME2",
            "COMPLEMENT",
            "STREET2",
        ],
    ),
    (
        Col::Street,
        &[
            "STRASSE",
            "STRASSEHAUSNUMMER",
            "STRASSEUNDHAUSNUMMER",
            "STRASSENR",
            "STR",
            "STREET",
            "ADDRESS",
            "ADDRESSLINE1",
            "ADDRESS1",
            "ADRESSE",
            "ANSCHRIFT",
            "RUE",
            "RECHNUNGSADRESSESTRASSE",
            "ADDRESS1STREET",
        ],
    ),
    (Col::HouseNo, &["HAUSNUMMER", "HAUSNR", "HOUSENUMBER"]),
    (
        Col::Postcode,
        &[
            "PLZ",
            "POSTLEITZAHL",
            "ZIP",
            "ZIPCODE",
            "POSTCODE",
            "POSTALCODE",
            "CODEPOSTAL",
            "CP",
            "ADDRESS1POSTALCODE",
        ],
    ),
    (
        Col::City,
        &[
            "ORT",
            "STADT",
            "CITY",
            "TOWN",
            "VILLE",
            "WOHNORT",
            "ADDRESS1CITY",
        ],
    ),
    (
        Col::Region,
        &["BUNDESLAND", "REGION", "STATE", "PROVINCE", "KANTON"],
    ),
    (
        Col::Country,
        &[
            "LAND",
            "LAENDERCODE",
            "COUNTRY",
            "COUNTRYCODE",
            "PAYS",
            "ADDRESS1COUNTRY",
        ],
    ),
    (
        Col::Mail,
        &[
            "EMAIL",
            "EMAILADRESSE",
            "EMAILADDRESS",
            "MAIL",
            "EMAIL1VALUE",
            "EMAIL1",
            "RECHNUNGSEMAIL",
            "COURRIEL",
        ],
    ),
    (
        Col::Phone,
        &[
            "TELEFON",
            "TELEFONNUMMER",
            "PHONE",
            "PHONENUMBER",
            "TEL",
            "TELEPHONE",
            "PHONE1VALUE",
            "TELEFON1",
            "MOBIL",
        ],
    ),
    (
        Col::VatId,
        &[
            "USTID",
            "USTIDNR",
            "USTIDNUMMER",
            "UMSATZSTEUERID",
            "UMSATZSTEUERIDENTIFIKATIONSNUMMER",
            "VATID",
            "VATNUMBER",
            "VATREGNO",
            "UID",
            "UIDNUMMER",
            "TVA",
            "TVAINTRACOMMUNAUTAIRE",
            "NUMEROTVA",
            "VATNO",
        ],
    ),
    (Col::TaxNo, &["STEUERNUMMER", "TAXNUMBER", "TAXID"]),
    (
        Col::Contact,
        &[
            "ANSPRECHPARTNER",
            "KONTAKTPERSON",
            "CONTACT",
            "CONTACTPERSON",
            "CONTACTNAME",
            "INTERLOCUTEUR",
            "ZUHAENDEN",
        ],
    ),
];

const COUNTRY: &[(&str, &[&str])] = &[
    ("DE", &["DEUTSCHLAND", "GERMANY", "ALLEMAGNE", "D", "DEU"]),
    ("AT", &["OESTERREICH", "AUSTRIA", "AUTRICHE", "A", "AUT"]),
    ("CH", &["SCHWEIZ", "SWITZERLAND", "SUISSE", "CHE"]),
    ("FR", &["FRANKREICH", "FRANCE", "F", "FRA"]),
    (
        "NL",
        &["NIEDERLANDE", "NETHERLANDS", "PAYSBAS", "NLD", "HOLLAND"],
    ),
    ("BE", &["BELGIEN", "BELGIUM", "BELGIQUE", "BEL"]),
    ("LU", &["LUXEMBURG", "LUXEMBOURG", "LUX"]),
    ("IT", &["ITALIEN", "ITALY", "ITALIE", "ITA", "ITALIA"]),
    ("ES", &["SPANIEN", "SPAIN", "ESPAGNE", "ESP", "ESPANA"]),
    ("PT", &["PORTUGAL", "PRT"]),
    ("PL", &["POLEN", "POLAND", "POLOGNE", "POL", "POLSKA"]),
    ("CZ", &["TSCHECHIEN", "CZECHIA", "CZECHREPUBLIC", "CZE"]),
    ("DK", &["DAENEMARK", "DENMARK", "DANEMARK", "DNK"]),
    ("SE", &["SCHWEDEN", "SWEDEN", "SUEDE", "SWE"]),
    ("FI", &["FINNLAND", "FINLAND", "FINLANDE", "FIN"]),
    ("IE", &["IRLAND", "IRELAND", "IRLANDE", "IRL"]),
    (
        "GB",
        &[
            "GROSSBRITANNIEN",
            "UNITEDKINGDOM",
            "UK",
            "GREATBRITAIN",
            "ENGLAND",
            "ROYAUMEUNI",
            "GBR",
            "VEREINIGTESKOENIGREICH",
        ],
    ),
    (
        "US",
        &[
            "USA",
            "UNITEDSTATES",
            "VEREINIGTESTAATEN",
            "ETATSUNIS",
            "UNITEDSTATESOFAMERICA",
        ],
    ),
    ("NO", &["NORWEGEN", "NORWAY", "NORVEGE", "NOR"]),
    ("LI", &["LIECHTENSTEIN", "LIE"]),
];

fn country(s: &str, vat_id: &str, home: &str) -> String {
    let f = fold(s);
    if let Some((c, _)) = COUNTRY
        .iter()
        .find(|(c, n)| *c == f || n.contains(&f.as_str()))
    {
        return (*c).into();
    }
    if f.len() == 2 && f.bytes().all(|b| b.is_ascii_uppercase()) {
        return f;
    }
    // A VAT ID starts with its country. An unknown country stays empty to be filled in.
    let v = fold(vat_id);
    if f.is_empty() {
        if v.len() > 6 && v.as_bytes()[..2].iter().all(u8::is_ascii_uppercase) {
            return if v.starts_with("EL") {
                "GR".into()
            } else {
                v[..2].into()
            };
        }
        return home.into();
    }
    String::new()
}

fn text(bytes: &[u8]) -> String {
    if let Some((enc, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return enc.decode(bytes).0.into_owned();
    }
    std::str::from_utf8(bytes).map_or_else(
        |_| encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
        str::to_owned,
    )
}

fn tidy(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(200)
        .collect()
}

pub fn read(bytes: &[u8], home: &str) -> Result<Vec<Party>, String> {
    if bytes.contains(&0) && !bytes.starts_with(b"\xff\xfe") && !bytes.starts_with(b"\xfe\xff") {
        return Err(if bytes.starts_with(b"PK") {
            "This is a spreadsheet or a zip. Save it as CSV and choose that file.".into()
        } else {
            NOTHING.into()
        });
    }
    let t = text(bytes);
    let mut out = if t.to_uppercase().contains("BEGIN:VCARD") {
        cards(&t, home)
    } else {
        table(&t, home)
    };
    out.retain(|p| !p.name.is_empty());
    if out.is_empty() {
        return Err(NOTHING.into());
    }
    if out.len() > MOST {
        return Err("This file holds more than 20,000 contacts. Export only your clients.".into());
    }
    Ok(out)
}

fn table(t: &str, home: &str) -> Vec<Party> {
    let mut best: (usize, u8) = (0, b';');
    let find = |r: &csv::StringRecord| -> Vec<(Col, usize)> {
        let keys: Vec<String> = r.iter().map(fold).collect();
        NAMES
            .iter()
            .filter_map(|(c, n)| {
                n.iter()
                    .find_map(|n| keys.iter().position(|k| k == n))
                    .map(|i| (*c, i))
            })
            .collect()
    };
    let open = |d: u8| {
        csv::ReaderBuilder::new()
            .delimiter(d)
            .has_headers(false)
            .flexible(true)
            .from_reader(t.as_bytes())
    };
    for d in *b";,\t" {
        if let Some(Ok(r)) = open(d).records().next() {
            let n = find(&r).len();
            if n > best.0 {
                best = (n, d);
            }
        }
    }
    if best.0 < 2 {
        return vec![];
    }
    let mut rows = open(best.1).into_records().filter_map(Result::ok);
    let Some(head) = rows.next() else {
        return vec![];
    };
    let cols = find(&head);
    rows.take(MOST + 1)
        .map(|r| {
            let get = |c: Col| {
                cols.iter()
                    .find(|x| x.0 == c)
                    .and_then(|x| r.get(x.1))
                    .map(tidy)
                    .unwrap_or_default()
            };
            let person = tidy(&format!("{} {}", get(Col::First), get(Col::Last)));
            let mut name = get(Col::Company);
            let mut contact = get(Col::Contact);
            let plain = get(Col::Name);
            if name.is_empty() {
                name = if plain.is_empty() || (!person.is_empty() && person.contains(&plain)) {
                    person
                } else {
                    plain
                };
            } else if contact.is_empty() {
                contact = if person.is_empty() { plain } else { person };
            }
            if contact == name {
                contact.clear();
            }
            let vat_id = fold(&get(Col::VatId));
            Party {
                address: Address {
                    line1: tidy(&format!("{} {}", get(Col::Street), get(Col::HouseNo))),
                    line2: get(Col::Extra),
                    postcode: get(Col::Postcode),
                    city: get(Col::City),
                    region: get(Col::Region),
                    country: country(&get(Col::Country), &vat_id, home),
                },
                name,
                vat_id,
                tax_number: get(Col::TaxNo),
                contact_name: contact,
                phone: get(Col::Phone),
                email: get(Col::Mail),
                ..Party::default()
            }
        })
        .collect()
}

fn cards(t: &str, home: &str) -> Vec<Party> {
    // Long lines are folded with a space at the start of the next one.
    let joined = t
        .replace("\r\n", "\n")
        .replace("\n ", "")
        .replace("\n\t", "");
    let plain = |s: &str| {
        s.replace("\\n", " ")
            .replace("\\N", " ")
            .replace("\\,", ",")
            .replace("\\:", ":")
            .replace("\\\\", "\\")
    };
    let mut out = vec![];
    let mut p = Party::default();
    let mut person = String::new();
    let mut seen_country = String::new();
    for l in joined.lines() {
        let Some((key, v)) = l.split_once(':') else {
            continue;
        };
        let up = key.to_uppercase();
        let name = up.split(';').next().unwrap_or_default();
        let name = name.rsplit('.').next().unwrap_or_default();
        let parts: Vec<String> = v
            .replace("\\;", "\u{1}")
            .split(';')
            .map(|x| tidy(&plain(&x.replace('\u{1}', ";"))))
            .collect();
        match name {
            "BEGIN" => {
                p = Party::default();
                person.clear();
                seen_country.clear();
            }
            "ORG" if p.name.is_empty() => p.name.clone_from(&parts[0]),
            "FN" => person = parts.join(";"),
            "EMAIL" if p.email.is_empty() => p.email.clone_from(&parts[0]),
            "TEL" if p.phone.is_empty() => p.phone = parts[0].trim_start_matches("tel:").into(),
            "ADR" if p.address.city.is_empty() => {
                let a = |i: usize| parts.get(i).cloned().unwrap_or_default();
                p.address = Address {
                    line1: a(2),
                    line2: a(1),
                    city: a(3),
                    region: a(4),
                    postcode: a(5),
                    country: String::new(),
                };
                seen_country = a(6);
            }
            "END" => {
                if p.name.is_empty() {
                    p.name.clone_from(&person);
                } else if p.name != person {
                    p.contact_name.clone_from(&person);
                }
                p.address.country = country(&seen_country, "", home);
                out.push(std::mem::take(&mut p));
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_german_export_in_latin1() {
        let t = "Kundennummer;Firma;Vorname;Nachname;Straße;Hausnummer;PLZ;Ort;Land;E-Mail;USt-IdNr.\r\n10001;Rösterei Nordlicht;Kai;Falk;Hafenweg;9;24103;Kiel;Deutschland;post@nordlicht.example;DE 999 000 002\r\n10002;;Edda;Sommerfeld;Gartenweg;17;01067;Dresden;;;\r\n;;;;;;;;;;\r\n10003;Atelier Wien;;;Ring;1;1010;Wien;Österreich;;\r\n";
        let v = read(&encoding_rs::WINDOWS_1252.encode(t).0, "DE").unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].name, "Rösterei Nordlicht");
        assert_eq!(v[0].contact_name, "Kai Falk");
        assert_eq!(v[0].address.line1, "Hafenweg 9");
        assert_eq!(v[0].vat_id, "DE999000002");
        assert_eq!(v[1].name, "Edda Sommerfeld");
        assert_eq!(v[1].address.postcode, "01067", "leading zeros stay");
        assert_eq!(v[1].address.country, "DE");
        assert_eq!(v[2].address.country, "AT");
    }

    #[test]
    fn an_english_export_and_an_unknown_country() {
        let v = read(b"\xEF\xBB\xBFName,Address,City,Postal Code,Country,VAT number\n\"Smith, Jones\",1 High St,Leeds,LS1,United Kingdom,GB123456789\nX,,,,Atlantis,\n", "DE").unwrap();
        assert_eq!(v[0].name, "Smith, Jones");
        assert_eq!(v[0].address.country, "GB");
        assert_eq!(v[1].address.country, "");
    }

    #[test]
    fn vcards() {
        let t = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Claire Vasseur\r\nORG:Maison Aubépine\\; SARL;Compta\r\nitem1.ADR;TYPE=WORK:;;14 rue des\r\n  Tisserands;Lyon;;69001;France\r\nEMAIL;TYPE=INTERNET:compta@aubepine.example\r\nEND:VCARD\r\nBEGIN:VCARD\r\nFN:Edda\r\nEND:VCARD\r\n";
        let v = read(t.as_bytes(), "DE").unwrap();
        assert_eq!(v[0].name, "Maison Aubépine; SARL");
        assert_eq!(v[0].contact_name, "Claire Vasseur");
        assert_eq!(v[0].address.line1, "14 rue des Tisserands");
        assert_eq!(v[0].address.country, "FR");
        assert_eq!(v[1].name, "Edda");
    }

    #[test]
    fn other_files_are_refused() {
        for b in [&b"PK\x03\x04\x00"[..], b"", b"hello", b"Date;Amount\n1;2\n"] {
            assert!(read(b, "DE").is_err());
        }
    }
}
