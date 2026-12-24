// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Read UBL 2.1 and CII D16B files into the semantic model.
//!
//! `roxmltree` refuses document type declarations, so external entities and
//! entity expansion are not reachable from a received file.

use super::model::*;
use roxmltree::{Document as Doc, Node};

/// Received files above this size are refused.
pub const MAX_XML: usize = 32 * 1024 * 1024;

type N<'a> = Node<'a, 'a>;

fn kids<'a>(n: N<'a>, name: &'a str) -> impl Iterator<Item = N<'a>> {
    n.children()
        .filter(move |c| c.is_element() && c.tag_name().name() == name)
}
fn at<'a>(n: N<'a>, path: &'a str) -> Option<N<'a>> {
    path.split('/').try_fold(n, |n, p| kids(n, p).next())
}
fn value(n: N) -> Txt {
    let s: String = n
        .children()
        .filter(Node::is_text)
        .filter_map(|c| c.text())
        .collect();
    (!s.trim().is_empty()).then_some(s)
}
fn txt(n: N, path: &str) -> Txt {
    // Rebinding the lifetime of `path` is not needed: the walk only borrows it.
    let mut cur = n;
    for p in path.split('/') {
        cur = cur
            .children()
            .find(|c| c.is_element() && c.tag_name().name() == p)?;
    }
    value(cur).map(|s| s.trim().to_owned())
}
fn raw(n: N, path: &str) -> Txt {
    let mut cur = n;
    for p in path.split('/') {
        cur = cur
            .children()
            .find(|c| c.is_element() && c.tag_name().name() == p)?;
    }
    value(cur)
}
fn scheme(n: N) -> Option<Scheme> {
    Some(Scheme {
        value: value(n)?.trim().into(),
        scheme: n
            .attribute("schemeID")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(Into::into),
    })
}
fn some<T: Default + PartialEq>(v: T) -> Option<T> {
    (v != T::default()).then_some(v)
}

pub fn parse(xml: &str) -> Result<EInvoice, String> {
    if xml.len() > MAX_XML {
        return Err("This file is larger than 32 MB, which no invoice should be.".into());
    }
    let xml = xml.trim_start_matches('\u{feff}');
    let doc = Doc::parse(xml).map_err(|e| {
        format!("This is not well-formed XML ({e}). Ask the sender for a new copy.")
    })?;
    let root = doc.root_element();
    let ns = root.tag_name().namespace().unwrap_or("");
    match root.tag_name().name() {
        "CrossIndustryInvoice" if ns.contains("CrossIndustryInvoice:100") => Ok(cii(root)),
        "Invoice" if ns.ends_with("Invoice-2") => Ok(ubl(root, false)),
        "CreditNote" if ns.ends_with("CreditNote-2") => Ok(ubl(root, true)),
        "CrossIndustryDocument" => Err(
            "This is a ZUGFeRD 1.0 file. That format predates EN 16931 and is no longer accepted as an e-invoice. Ask the sender for ZUGFeRD 2 or XRechnung."
                .into(),
        ),
        other => Err(format!(
            "This XML starts with “{other}”, which is not an EN 16931 invoice. Billwright reads UBL Invoice, UBL CreditNote and CII files."
        )),
    }
}

/// `YYYYMMDD` becomes ISO. Anything else is kept so the validator can point at it.
fn cii_date(n: N, path: &str) -> Txt {
    let v = txt(n, path)?;
    if v.len() == 8 && v.bytes().all(|b| b.is_ascii_digit()) {
        Some(format!("{}-{}-{}", &v[..4], &v[4..6], &v[6..]))
    } else {
        Some(v)
    }
}

fn cii_address(n: N) -> EAddress {
    EAddress {
        line1: txt(n, "LineOne"),
        line2: txt(n, "LineTwo"),
        line3: txt(n, "LineThree"),
        city: txt(n, "CityName"),
        postcode: txt(n, "PostcodeCode"),
        region: txt(n, "CountrySubDivisionName"),
        country: txt(n, "CountryID"),
    }
}

fn cii_party(n: N) -> EParty {
    let mut p = EParty {
        name: txt(n, "Name"),
        legal_info: txt(n, "Description"),
        trading_name: txt(n, "SpecifiedLegalOrganization/TradingBusinessName"),
        legal_id: at(n, "SpecifiedLegalOrganization/ID").and_then(scheme),
        endpoint: at(n, "URIUniversalCommunication/URIID").and_then(scheme),
        address: at(n, "PostalTradeAddress").map(cii_address),
        contact: at(n, "DefinedTradeContact").map(|c| EContact {
            name: txt(c, "PersonName").or_else(|| txt(c, "DepartmentName")),
            phone: txt(c, "TelephoneUniversalCommunication/CompleteNumber"),
            email: txt(c, "EmailURIUniversalCommunication/URIID"),
        }),
        ..EParty::default()
    };
    p.ids = kids(n, "ID")
        .chain(kids(n, "GlobalID"))
        .filter_map(scheme)
        .collect();
    for id in kids(n, "SpecifiedTaxRegistration")
        .flat_map(|r| kids(r, "ID"))
        .filter_map(scheme)
    {
        match id.scheme.as_deref() {
            Some("VA") => p.vat_id = Some(id.value),
            Some("FC") => p.tax_id = Some(id.value),
            _ => {}
        }
    }
    p
}

fn cii_allowance(n: N) -> AllowanceCharge {
    AllowanceCharge {
        charge: matches!(
            txt(n, "ChargeIndicator/Indicator").as_deref(),
            Some("true" | "1")
        ),
        amount: txt(n, "ActualAmount"),
        base: txt(n, "BasisAmount"),
        percent: txt(n, "CalculationPercent"),
        reason: txt(n, "Reason"),
        reason_code: txt(n, "ReasonCode"),
        category: txt(n, "CategoryTradeTax/CategoryCode"),
        rate: txt(n, "CategoryTradeTax/RateApplicablePercent"),
    }
}

fn cii_period(n: N) -> Option<Period> {
    at(n, "BillingSpecifiedPeriod").map(|p| Period {
        start: cii_date(p, "StartDateTime/DateTimeString"),
        end: cii_date(p, "EndDateTime/DateTimeString"),
    })
}

fn cii_line(n: N) -> ELine {
    let price = at(n, "SpecifiedLineTradeAgreement/NetPriceProductTradePrice");
    let gross = at(n, "SpecifiedLineTradeAgreement/GrossPriceProductTradePrice");
    let base = price
        .and_then(|p| at(p, "BasisQuantity"))
        .or_else(|| gross.and_then(|p| at(p, "BasisQuantity")));
    let qty = at(n, "SpecifiedLineTradeDelivery/BilledQuantity");
    let set = at(n, "SpecifiedLineTradeSettlement");
    let tax = set.and_then(|s| at(s, "ApplicableTradeTax"));
    ELine {
        id: txt(n, "AssociatedDocumentLineDocument/LineID"),
        note: txt(n, "AssociatedDocumentLineDocument/IncludedNote/Content"),
        quantity: qty.and_then(value).map(|s| s.trim().into()),
        unit: qty.and_then(|q| q.attribute("unitCode")).map(Into::into),
        net: txt(
            n,
            "SpecifiedLineTradeSettlement/SpecifiedTradeSettlementLineMonetarySummation/LineTotalAmount",
        ),
        order_line: txt(
            n,
            "SpecifiedLineTradeAgreement/BuyerOrderReferencedDocument/LineID",
        ),
        period: set.and_then(cii_period),
        allowances: set
            .map(|s| {
                kids(s, "SpecifiedTradeAllowanceCharge")
                    .map(cii_allowance)
                    .collect()
            })
            .unwrap_or_default(),
        price: price.and_then(|p| txt(p, "ChargeAmount")),
        gross_price: gross.and_then(|p| txt(p, "ChargeAmount")),
        price_discount: gross.and_then(|p| txt(p, "AppliedTradeAllowanceCharge/ActualAmount")),
        base_quantity: base.and_then(value).map(|s| s.trim().into()),
        base_unit: base.and_then(|b| b.attribute("unitCode")).map(Into::into),
        name: txt(n, "SpecifiedTradeProduct/Name"),
        description: txt(n, "SpecifiedTradeProduct/Description"),
        seller_item_id: txt(n, "SpecifiedTradeProduct/SellerAssignedID"),
        buyer_item_id: txt(n, "SpecifiedTradeProduct/BuyerAssignedID"),
        standard_id: at(n, "SpecifiedTradeProduct/GlobalID").and_then(scheme),
        category: tax.and_then(|t| txt(t, "CategoryCode")),
        rate: tax.and_then(|t| txt(t, "RateApplicablePercent")),
    }
}

fn cii(root: N) -> EInvoice {
    let mut e = EInvoice {
        syntax: Syntax::Cii,
        business_process: txt(
            root,
            "ExchangedDocumentContext/BusinessProcessSpecifiedDocumentContextParameter/ID",
        ),
        specification_id: txt(
            root,
            "ExchangedDocumentContext/GuidelineSpecifiedDocumentContextParameter/ID",
        ),
        number: txt(root, "ExchangedDocument/ID"),
        type_code: txt(root, "ExchangedDocument/TypeCode"),
        issue_date: cii_date(root, "ExchangedDocument/IssueDateTime/DateTimeString"),
        ..EInvoice::default()
    };
    if let Some(d) = at(root, "ExchangedDocument") {
        e.notes = kids(d, "IncludedNote")
            .filter_map(|n| {
                Some(Note {
                    subject: txt(n, "SubjectCode"),
                    text: txt(n, "Content")?,
                })
            })
            .collect();
    }
    let Some(tx) = at(root, "SupplyChainTradeTransaction") else {
        return e;
    };
    e.lines = kids(tx, "IncludedSupplyChainTradeLineItem")
        .map(cii_line)
        .collect();
    if let Some(a) = at(tx, "ApplicableHeaderTradeAgreement") {
        e.buyer_reference = txt(a, "BuyerReference");
        e.seller = at(a, "SellerTradeParty").map(cii_party);
        e.buyer = at(a, "BuyerTradeParty").map(cii_party);
        e.tax_representative = at(a, "SellerTaxRepresentativeTradeParty").map(cii_party);
        e.sales_order_reference = txt(a, "SellerOrderReferencedDocument/IssuerAssignedID");
        e.order_reference = txt(a, "BuyerOrderReferencedDocument/IssuerAssignedID");
        e.contract_reference = txt(a, "ContractReferencedDocument/IssuerAssignedID");
        e.project_reference = txt(a, "SpecifiedProcuringProject/ID");
        e.attachments = kids(a, "AdditionalReferencedDocument")
            .filter(|n| txt(*n, "TypeCode").is_none_or(|c| c == "916"))
            .map(|n| {
                let bin = at(n, "AttachmentBinaryObject");
                Attachment {
                    id: txt(n, "IssuerAssignedID"),
                    description: txt(n, "Name"),
                    url: txt(n, "URIID"),
                    filename: bin.and_then(|b| b.attribute("filename")).map(Into::into),
                    mime: bin.and_then(|b| b.attribute("mimeCode")).map(Into::into),
                }
            })
            .collect();
    }
    if let Some(d) = at(tx, "ApplicableHeaderTradeDelivery") {
        e.delivery = some(Delivery {
            name: txt(d, "ShipToTradeParty/Name"),
            date: cii_date(
                d,
                "ActualDeliverySupplyChainEvent/OccurrenceDateTime/DateTimeString",
            ),
            address: at(d, "ShipToTradeParty/PostalTradeAddress").map(cii_address),
        });
    }
    let Some(s) = at(tx, "ApplicableHeaderTradeSettlement") else {
        return e;
    };
    e.currency = txt(s, "InvoiceCurrencyCode");
    e.tax_currency = txt(s, "TaxCurrencyCode");
    e.remittance = txt(s, "PaymentReference");
    e.payee_name = txt(s, "PayeeTradeParty/Name");
    e.period = cii_period(s);
    e.terms = at(s, "SpecifiedTradePaymentTerms").and_then(|n| raw(n, "Description"));
    e.due_date = cii_date(
        s,
        "SpecifiedTradePaymentTerms/DueDateDateTime/DateTimeString",
    );
    let mandate = txt(s, "SpecifiedTradePaymentTerms/DirectDebitMandateID");
    let creditor_id = txt(s, "CreditorReferenceID");
    e.payments = kids(s, "SpecifiedTradeSettlementPaymentMeans")
        .map(|n| PaymentMeans {
            code: txt(n, "TypeCode"),
            text: txt(n, "Information"),
            iban: txt(n, "PayeePartyCreditorFinancialAccount/IBANID")
                .or_else(|| txt(n, "PayeePartyCreditorFinancialAccount/ProprietaryID")),
            account_name: txt(n, "PayeePartyCreditorFinancialAccount/AccountName"),
            bic: txt(n, "PayeeSpecifiedCreditorFinancialInstitution/BICID")
                .or_else(|| txt(n, "PayerSpecifiedDebtorFinancialInstitution/BICID")),
            card: txt(n, "ApplicableTradeSettlementFinancialCard/ID"),
            debited_iban: txt(n, "PayerPartyDebtorFinancialAccount/IBANID"),
            mandate: mandate.clone(),
            creditor_id: creditor_id.clone(),
        })
        .collect();
    e.breakdown = kids(s, "ApplicableTradeTax")
        .map(|n| Breakdown {
            taxable: txt(n, "BasisAmount"),
            tax: txt(n, "CalculatedAmount"),
            category: txt(n, "CategoryCode"),
            rate: txt(n, "RateApplicablePercent"),
            reason: txt(n, "ExemptionReason"),
            reason_code: txt(n, "ExemptionReasonCode"),
        })
        .collect();
    if let Some(t) = at(s, "ApplicableTradeTax") {
        e.tax_point_date = cii_date(t, "TaxPointDate/DateString");
        e.tax_point_code = txt(t, "DueDateTypeCode");
    }
    e.allowances = kids(s, "SpecifiedTradeAllowanceCharge")
        .map(cii_allowance)
        .collect();
    e.preceding = kids(s, "InvoiceReferencedDocument")
        .map(|n| Preceding {
            number: txt(n, "IssuerAssignedID"),
            date: cii_date(n, "FormattedIssueDateTime/DateTimeString"),
        })
        .collect();
    e.totals = at(s, "SpecifiedTradeSettlementHeaderMonetarySummation").map(|n| {
        let tax: Vec<N> = kids(n, "TaxTotalAmount").collect();
        let same = |t: &&N| {
            t.attribute("currencyID")
                .is_none_or(|c| Some(c) == e.currency.as_deref())
        };
        let other = |t: &&N| {
            t.attribute("currencyID").is_some_and(|c| {
                Some(c) == e.tax_currency.as_deref() && Some(c) != e.currency.as_deref()
            })
        };
        let val = |t: &N| value(*t).map(|s| s.trim().to_owned());
        ETotals {
            lines: txt(n, "LineTotalAmount"),
            allowances: txt(n, "AllowanceTotalAmount"),
            charges: txt(n, "ChargeTotalAmount"),
            net: txt(n, "TaxBasisTotalAmount"),
            tax: tax.iter().find(same).and_then(val),
            tax_count: tax.iter().filter(same).count() as u32,
            tax_accounting: tax.iter().find(other).and_then(val),
            gross: txt(n, "GrandTotalAmount"),
            prepaid: txt(n, "TotalPrepaidAmount"),
            rounding: txt(n, "RoundingAmount"),
            due: txt(n, "DuePayableAmount"),
        }
    });
    e
}

fn ubl_address(n: N) -> EAddress {
    EAddress {
        line1: txt(n, "StreetName"),
        line2: txt(n, "AdditionalStreetName"),
        line3: txt(n, "AddressLine/Line"),
        city: txt(n, "CityName"),
        postcode: txt(n, "PostalZone"),
        region: txt(n, "CountrySubentity"),
        country: txt(n, "Country/IdentificationCode"),
    }
}

fn ubl_party(n: N) -> EParty {
    let mut p = EParty {
        name: txt(n, "PartyLegalEntity/RegistrationName"),
        trading_name: txt(n, "PartyName/Name"),
        legal_id: at(n, "PartyLegalEntity/CompanyID").and_then(scheme),
        legal_info: txt(n, "PartyLegalEntity/CompanyLegalForm"),
        endpoint: at(n, "EndpointID").and_then(scheme),
        address: at(n, "PostalAddress").map(ubl_address),
        contact: at(n, "Contact").map(|c| EContact {
            name: txt(c, "Name"),
            phone: txt(c, "Telephone"),
            email: txt(c, "ElectronicMail"),
        }),
        ..EParty::default()
    };
    p.ids = kids(n, "PartyIdentification")
        .filter_map(|i| at(i, "ID"))
        .filter_map(scheme)
        .filter(|s| s.scheme.as_deref() != Some("SEPA"))
        .collect();
    for t in kids(n, "PartyTaxScheme") {
        if txt(t, "TaxScheme/ID").is_some_and(|s| s.eq_ignore_ascii_case("VAT")) {
            p.vat_id = txt(t, "CompanyID");
        } else {
            p.tax_id = txt(t, "CompanyID");
        }
    }
    p
}

fn ubl_allowance(n: N) -> AllowanceCharge {
    AllowanceCharge {
        charge: matches!(txt(n, "ChargeIndicator").as_deref(), Some("true" | "1")),
        amount: txt(n, "Amount"),
        base: txt(n, "BaseAmount"),
        percent: txt(n, "MultiplierFactorNumeric"),
        reason: txt(n, "AllowanceChargeReason"),
        reason_code: txt(n, "AllowanceChargeReasonCode"),
        category: txt(n, "TaxCategory/ID"),
        rate: txt(n, "TaxCategory/Percent"),
    }
}

fn ubl_period(n: N) -> Option<Period> {
    at(n, "InvoicePeriod").map(|p| Period {
        start: txt(p, "StartDate"),
        end: txt(p, "EndDate"),
    })
}

fn ubl_line(n: N) -> ELine {
    let qty = at(n, "InvoicedQuantity").or_else(|| at(n, "CreditedQuantity"));
    let base = at(n, "Price/BaseQuantity");
    ELine {
        id: txt(n, "ID"),
        note: txt(n, "Note"),
        quantity: qty.and_then(value).map(|s| s.trim().into()),
        unit: qty.and_then(|q| q.attribute("unitCode")).map(Into::into),
        net: txt(n, "LineExtensionAmount"),
        order_line: txt(n, "OrderLineReference/LineID"),
        period: ubl_period(n),
        allowances: kids(n, "AllowanceCharge").map(ubl_allowance).collect(),
        price: txt(n, "Price/PriceAmount"),
        gross_price: txt(n, "Price/AllowanceCharge/BaseAmount"),
        price_discount: txt(n, "Price/AllowanceCharge/Amount"),
        base_quantity: base.and_then(value).map(|s| s.trim().into()),
        base_unit: base.and_then(|b| b.attribute("unitCode")).map(Into::into),
        name: txt(n, "Item/Name"),
        description: txt(n, "Item/Description"),
        seller_item_id: txt(n, "Item/SellersItemIdentification/ID"),
        buyer_item_id: txt(n, "Item/BuyersItemIdentification/ID"),
        standard_id: at(n, "Item/StandardItemIdentification/ID").and_then(scheme),
        category: txt(n, "Item/ClassifiedTaxCategory/ID"),
        rate: txt(n, "Item/ClassifiedTaxCategory/Percent"),
    }
}

fn ubl(root: N, credit: bool) -> EInvoice {
    let seller = at(root, "AccountingSupplierParty/Party");
    let creditor_id = seller
        .into_iter()
        .chain(at(root, "PayeeParty"))
        .flat_map(|p| kids(p, "PartyIdentification"))
        .filter_map(|i| at(i, "ID"))
        .find(|i| i.attribute("schemeID") == Some("SEPA"))
        .and_then(value);
    let currency = txt(root, "DocumentCurrencyCode");
    let tax_currency = txt(root, "TaxCurrencyCode");
    let mut e = EInvoice {
        syntax: Syntax::Ubl,
        credit_note_root: credit,
        specification_id: txt(root, "CustomizationID"),
        business_process: txt(root, "ProfileID"),
        number: txt(root, "ID"),
        issue_date: txt(root, "IssueDate"),
        type_code: txt(
            root,
            if credit {
                "CreditNoteTypeCode"
            } else {
                "InvoiceTypeCode"
            },
        ),
        tax_point_date: txt(root, "TaxPointDate"),
        tax_point_code: txt(root, "InvoicePeriod/DescriptionCode"),
        due_date: txt(root, "DueDate").or_else(|| txt(root, "PaymentMeans/PaymentDueDate")),
        buyer_reference: txt(root, "BuyerReference"),
        project_reference: txt(root, "ProjectReference/ID"),
        contract_reference: txt(root, "ContractDocumentReference/ID"),
        order_reference: txt(root, "OrderReference/ID"),
        sales_order_reference: txt(root, "OrderReference/SalesOrderID"),
        seller: seller.map(ubl_party),
        buyer: at(root, "AccountingCustomerParty/Party").map(ubl_party),
        payee_name: txt(root, "PayeeParty/PartyName/Name"),
        period: ubl_period(root),
        remittance: txt(root, "PaymentMeans/PaymentID"),
        terms: at(root, "PaymentTerms").and_then(|n| raw(n, "Note")),
        currency: currency.clone(),
        tax_currency: tax_currency.clone(),
        ..EInvoice::default()
    };
    e.notes = kids(root, "Note")
        .filter_map(value)
        .map(|s| {
            let s = s.trim();
            match s.strip_prefix('#').and_then(|r| r.split_once('#')) {
                Some((code, rest)) if code.len() == 3 && !rest.is_empty() => Note {
                    subject: Some(code.into()),
                    text: rest.into(),
                },
                _ => Note {
                    subject: None,
                    text: s.into(),
                },
            }
        })
        .collect();
    e.tax_representative = at(root, "TaxRepresentativeParty").map(|n| {
        let p = ubl_party(n);
        EParty {
            name: p.trading_name.clone().or_else(|| p.name.clone()),
            trading_name: None,
            ..p
        }
    });
    e.preceding = kids(root, "BillingReference")
        .map(|n| Preceding {
            number: txt(n, "InvoiceDocumentReference/ID"),
            date: txt(n, "InvoiceDocumentReference/IssueDate"),
        })
        .collect();
    e.delivery = at(root, "Delivery").and_then(|d| {
        some(Delivery {
            name: txt(d, "DeliveryParty/PartyName/Name"),
            date: txt(d, "ActualDeliveryDate"),
            address: at(d, "DeliveryLocation/Address").map(ubl_address),
        })
    });
    e.attachments = kids(root, "AdditionalDocumentReference")
        .filter(|n| txt(*n, "DocumentTypeCode").is_none())
        .map(|n| {
            let bin = at(n, "Attachment/EmbeddedDocumentBinaryObject");
            Attachment {
                id: txt(n, "ID"),
                description: txt(n, "DocumentDescription"),
                url: txt(n, "Attachment/ExternalReference/URI"),
                filename: bin.and_then(|b| b.attribute("filename")).map(Into::into),
                mime: bin.and_then(|b| b.attribute("mimeCode")).map(Into::into),
            }
        })
        .collect();
    e.payments = kids(root, "PaymentMeans")
        .map(|n| PaymentMeans {
            code: txt(n, "PaymentMeansCode"),
            text: at(n, "PaymentMeansCode")
                .and_then(|c| c.attribute("name"))
                .map(Into::into),
            iban: txt(n, "PayeeFinancialAccount/ID"),
            account_name: txt(n, "PayeeFinancialAccount/Name"),
            bic: txt(n, "PayeeFinancialAccount/FinancialInstitutionBranch/ID"),
            card: txt(n, "CardAccount/PrimaryAccountNumberID"),
            mandate: txt(n, "PaymentMandate/ID"),
            debited_iban: txt(n, "PaymentMandate/PayerFinancialAccount/ID"),
            creditor_id: creditor_id.clone(),
        })
        .collect();
    e.allowances = kids(root, "AllowanceCharge").map(ubl_allowance).collect();
    let taxes: Vec<N> = kids(root, "TaxTotal").collect();
    let tax_in = |c: &Txt| {
        taxes
            .iter()
            .find(|t| at(**t, "TaxAmount").and_then(|a| a.attribute("currencyID")) == c.as_deref())
    };
    let main = tax_in(&currency).or(taxes.first());
    let main_currency = main
        .and_then(|t| at(*t, "TaxAmount"))
        .and_then(|a| a.attribute("currencyID"));
    let tax_count = taxes
        .iter()
        .filter_map(|t| at(*t, "TaxAmount"))
        .filter(|a| a.attribute("currencyID") == main_currency)
        .count() as u32;
    e.breakdown = taxes
        .iter()
        .flat_map(|t| kids(*t, "TaxSubtotal"))
        .map(|n| Breakdown {
            taxable: txt(n, "TaxableAmount"),
            tax: txt(n, "TaxAmount"),
            category: txt(n, "TaxCategory/ID"),
            rate: txt(n, "TaxCategory/Percent"),
            reason: txt(n, "TaxCategory/TaxExemptionReason"),
            reason_code: txt(n, "TaxCategory/TaxExemptionReasonCode"),
        })
        .collect();
    let sums = at(root, "LegalMonetaryTotal").or(main.copied());
    e.totals = sums.map(|n| ETotals {
        lines: txt(n, "LineExtensionAmount"),
        allowances: txt(n, "AllowanceTotalAmount"),
        charges: txt(n, "ChargeTotalAmount"),
        net: txt(n, "TaxExclusiveAmount"),
        tax: main.and_then(|t| txt(*t, "TaxAmount")),
        tax_count,
        tax_accounting: if tax_currency.is_some() && tax_currency != currency {
            tax_in(&tax_currency).and_then(|t| txt(*t, "TaxAmount"))
        } else {
            None
        },
        gross: txt(n, "TaxInclusiveAmount"),
        prepaid: txt(n, "PrepaidAmount"),
        rounding: txt(n, "PayableRoundingAmount"),
        due: txt(n, "PayableAmount"),
    });
    e.lines = kids(root, "InvoiceLine")
        .chain(kids(root, "CreditNoteLine"))
        .map(ubl_line)
        .collect();
    e
}
