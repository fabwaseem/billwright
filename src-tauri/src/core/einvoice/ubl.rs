// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! OASIS UBL 2.1 Invoice and CreditNote.

use super::model::*;
use super::xml::Xml;

fn address(x: &mut Xml, name: &'static str, a: &EAddress) {
    x.group(name, |x| {
        x.opt("cbc:StreetName", &a.line1);
        x.opt("cbc:AdditionalStreetName", &a.line2);
        x.opt("cbc:CityName", &a.city);
        x.opt("cbc:PostalZone", &a.postcode);
        x.opt("cbc:CountrySubentity", &a.region);
        x.group("cac:AddressLine", |x| x.opt("cbc:Line", &a.line3));
        x.group("cac:Country", |x| {
            x.opt("cbc:IdentificationCode", &a.country)
        });
    });
}

fn scheme(x: &mut Xml, name: &str, s: &Scheme) {
    x.attr(
        name,
        &s.value,
        &[("schemeID", s.scheme.as_deref().unwrap_or(""))],
    );
}

fn party(x: &mut Xml, p: &EParty, creditor: Option<&String>) {
    if let Some(e) = &p.endpoint {
        scheme(x, "cbc:EndpointID", e);
    }
    for id in &p.ids {
        x.group("cac:PartyIdentification", |x| scheme(x, "cbc:ID", id));
    }
    if let Some(c) = creditor {
        x.group("cac:PartyIdentification", |x| {
            x.attr("cbc:ID", c, &[("schemeID", "SEPA")])
        });
    }
    x.group("cac:PartyName", |x| x.opt("cbc:Name", &p.trading_name));
    if let Some(a) = &p.address {
        address(x, "cac:PostalAddress", a);
    }
    for (id, s) in [(&p.vat_id, "VAT"), (&p.tax_id, "FC")] {
        if id.is_some() {
            x.group("cac:PartyTaxScheme", |x| {
                x.opt("cbc:CompanyID", id);
                x.group("cac:TaxScheme", |x| x.text("cbc:ID", s));
            });
        }
    }
    x.group("cac:PartyLegalEntity", |x| {
        x.opt("cbc:RegistrationName", &p.name);
        if let Some(l) = &p.legal_id {
            scheme(x, "cbc:CompanyID", l);
        }
        x.opt("cbc:CompanyLegalForm", &p.legal_info);
    });
    if let Some(c) = &p.contact {
        x.group("cac:Contact", |x| {
            x.opt("cbc:Name", &c.name);
            x.opt("cbc:Telephone", &c.phone);
            x.opt("cbc:ElectronicMail", &c.email);
        });
    }
}

fn tax_category(
    x: &mut Xml,
    name: &'static str,
    category: &Txt,
    rate: &Txt,
    why: Option<&Breakdown>,
) {
    x.group(name, |x| {
        x.opt("cbc:ID", category);
        x.opt("cbc:Percent", rate);
        if let Some(b) = why {
            x.opt("cbc:TaxExemptionReasonCode", &b.reason_code);
            x.opt("cbc:TaxExemptionReason", &b.reason);
        }
        x.group("cac:TaxScheme", |x| x.text("cbc:ID", "VAT"));
    });
}

fn money(x: &mut Xml, name: &str, v: &Txt, currency: &str) {
    if let Some(v) = v {
        x.attr(name, v, &[("currencyID", currency)]);
    }
}

fn allowance(x: &mut Xml, a: &AllowanceCharge, currency: &str, header: bool) {
    x.group("cac:AllowanceCharge", |x| {
        x.text(
            "cbc:ChargeIndicator",
            if a.charge { "true" } else { "false" },
        );
        x.opt("cbc:AllowanceChargeReasonCode", &a.reason_code);
        x.opt("cbc:AllowanceChargeReason", &a.reason);
        x.opt("cbc:MultiplierFactorNumeric", &a.percent);
        money(x, "cbc:Amount", &a.amount, currency);
        money(x, "cbc:BaseAmount", &a.base, currency);
        if header {
            tax_category(x, "cac:TaxCategory", &a.category, &a.rate, None);
        }
    });
}

fn period(x: &mut Xml, p: &Option<Period>) {
    if let Some(p) = p {
        x.group("cac:InvoicePeriod", |x| {
            x.opt("cbc:StartDate", &p.start);
            x.opt("cbc:EndDate", &p.end);
        });
    }
}

fn line(x: &mut Xml, l: &ELine, currency: &str, credit: bool) {
    let (root, quantity) = if credit {
        ("cac:CreditNoteLine", "cbc:CreditedQuantity")
    } else {
        ("cac:InvoiceLine", "cbc:InvoicedQuantity")
    };
    x.group(root, |x| {
        x.opt("cbc:ID", &l.id);
        x.opt("cbc:Note", &l.note);
        if let Some(q) = &l.quantity {
            x.attr(
                quantity,
                q,
                &[("unitCode", l.unit.as_deref().unwrap_or(""))],
            );
        }
        money(x, "cbc:LineExtensionAmount", &l.net, currency);
        period(x, &l.period);
        x.group("cac:OrderLineReference", |x| {
            x.opt("cbc:LineID", &l.order_line)
        });
        for a in &l.allowances {
            allowance(x, a, currency, false);
        }
        x.group("cac:Item", |x| {
            x.opt("cbc:Description", &l.description);
            x.opt("cbc:Name", &l.name);
            x.group("cac:BuyersItemIdentification", |x| {
                x.opt("cbc:ID", &l.buyer_item_id)
            });
            x.group("cac:SellersItemIdentification", |x| {
                x.opt("cbc:ID", &l.seller_item_id)
            });
            if let Some(s) = &l.standard_id {
                x.group("cac:StandardItemIdentification", |x| scheme(x, "cbc:ID", s));
            }
            tax_category(x, "cac:ClassifiedTaxCategory", &l.category, &l.rate, None);
        });
        x.group("cac:Price", |x| {
            money(x, "cbc:PriceAmount", &l.price, currency);
            if let Some(q) = &l.base_quantity {
                x.attr(
                    "cbc:BaseQuantity",
                    q,
                    &[("unitCode", l.base_unit.as_deref().unwrap_or(""))],
                );
            }
            if l.gross_price.is_some() {
                x.group("cac:AllowanceCharge", |x| {
                    x.text("cbc:ChargeIndicator", "false");
                    money(x, "cbc:Amount", &l.price_discount, currency);
                    money(x, "cbc:BaseAmount", &l.gross_price, currency);
                });
            }
        });
    });
}

pub fn write(e: &EInvoice) -> String {
    let credit = e.credit_note_root;
    let (root, ns) = if credit {
        (
            "CreditNote",
            "urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2",
        )
    } else {
        (
            "Invoice",
            "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2",
        )
    };
    let mut x = Xml::new(
        root,
        &[
            ("xmlns", ns),
            (
                "xmlns:cac",
                "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2",
            ),
            (
                "xmlns:cbc",
                "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2",
            ),
        ],
    );
    let cur = e.currency.as_deref().unwrap_or("");
    x.opt("cbc:CustomizationID", &e.specification_id);
    x.opt("cbc:ProfileID", &e.business_process);
    x.opt("cbc:ID", &e.number);
    x.opt("cbc:IssueDate", &e.issue_date);
    if credit {
        x.opt("cbc:TaxPointDate", &e.tax_point_date);
        x.opt("cbc:CreditNoteTypeCode", &e.type_code);
    } else {
        x.opt("cbc:DueDate", &e.due_date);
        x.opt("cbc:InvoiceTypeCode", &e.type_code);
    }
    if !e.notes.is_empty() {
        // UBL allows BG-1 once; several notes are joined, as the CEN binding expects.
        let text = e
            .notes
            .iter()
            .map(|n| match &n.subject {
                Some(s) => format!("#{s}#{}", n.text),
                None => n.text.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        x.text("cbc:Note", &text);
    }
    if !credit {
        x.opt("cbc:TaxPointDate", &e.tax_point_date);
    }
    x.opt("cbc:DocumentCurrencyCode", &e.currency);
    x.opt("cbc:TaxCurrencyCode", &e.tax_currency);
    x.opt("cbc:BuyerReference", &e.buyer_reference);
    period(&mut x, &e.period);
    if e.order_reference.is_some() || e.sales_order_reference.is_some() {
        x.group("cac:OrderReference", |x| {
            x.opt("cbc:ID", &e.order_reference);
            x.opt("cbc:SalesOrderID", &e.sales_order_reference);
        });
    }
    for p in &e.preceding {
        x.group("cac:BillingReference", |x| {
            x.group("cac:InvoiceDocumentReference", |x| {
                x.opt("cbc:ID", &p.number);
                x.opt("cbc:IssueDate", &p.date);
            });
        });
    }
    x.group("cac:ContractDocumentReference", |x| {
        x.opt("cbc:ID", &e.contract_reference)
    });
    let creditor = e.payments.iter().find_map(|p| p.creditor_id.as_ref());
    if let Some(p) = &e.seller {
        x.group("cac:AccountingSupplierParty", |x| {
            x.group("cac:Party", |x| party(x, p, creditor));
        });
    }
    if let Some(p) = &e.buyer {
        x.group("cac:AccountingCustomerParty", |x| {
            x.group("cac:Party", |x| party(x, p, None))
        });
    }
    x.group("cac:PayeeParty", |x| {
        x.group("cac:PartyName", |x| x.opt("cbc:Name", &e.payee_name));
    });
    if let Some(p) = &e.tax_representative {
        x.group("cac:TaxRepresentativeParty", |x| {
            x.group("cac:PartyName", |x| x.opt("cbc:Name", &p.name));
            if let Some(a) = &p.address {
                address(x, "cac:PostalAddress", a);
            }
            x.group("cac:PartyTaxScheme", |x| {
                x.opt("cbc:CompanyID", &p.vat_id);
                x.group("cac:TaxScheme", |x| x.text("cbc:ID", "VAT"));
            });
        });
    }
    if let Some(d) = &e.delivery {
        x.group("cac:Delivery", |x| {
            x.opt("cbc:ActualDeliveryDate", &d.date);
            if let Some(a) = &d.address {
                x.group("cac:DeliveryLocation", |x| address(x, "cac:Address", a));
            }
            x.group("cac:DeliveryParty", |x| {
                x.group("cac:PartyName", |x| x.opt("cbc:Name", &d.name));
            });
        });
    }
    for p in &e.payments {
        x.group("cac:PaymentMeans", |x| {
            if let Some(c) = &p.code {
                x.attr(
                    "cbc:PaymentMeansCode",
                    c,
                    &[("name", p.text.as_deref().unwrap_or(""))],
                );
            }
            if credit {
                x.opt("cbc:PaymentDueDate", &e.due_date);
            }
            x.opt("cbc:PaymentID", &e.remittance);
            x.group("cac:PayeeFinancialAccount", |x| {
                x.opt("cbc:ID", &p.iban);
                x.opt("cbc:Name", &p.account_name);
                x.group("cac:FinancialInstitutionBranch", |x| {
                    x.opt("cbc:ID", &p.bic)
                });
            });
            x.group("cac:PaymentMandate", |x| {
                x.opt("cbc:ID", &p.mandate);
                x.group("cac:PayerFinancialAccount", |x| {
                    x.opt("cbc:ID", &p.debited_iban)
                });
            });
        });
    }
    x.group("cac:PaymentTerms", |x| x.opt("cbc:Note", &e.terms));
    for a in &e.allowances {
        allowance(&mut x, a, cur, true);
    }
    let sums = e.totals.clone().unwrap_or_default();
    x.group("cac:TaxTotal", |x| {
        money(x, "cbc:TaxAmount", &sums.tax, cur);
        for b in &e.breakdown {
            x.group("cac:TaxSubtotal", |x| {
                money(x, "cbc:TaxableAmount", &b.taxable, cur);
                money(x, "cbc:TaxAmount", &b.tax, cur);
                tax_category(x, "cac:TaxCategory", &b.category, &b.rate, Some(b));
            });
        }
    });
    if let Some(c) = &e.tax_currency {
        x.group("cac:TaxTotal", |x| {
            money(x, "cbc:TaxAmount", &sums.tax_accounting, c)
        });
    }
    x.group("cac:LegalMonetaryTotal", |x| {
        money(x, "cbc:LineExtensionAmount", &sums.lines, cur);
        money(x, "cbc:TaxExclusiveAmount", &sums.net, cur);
        money(x, "cbc:TaxInclusiveAmount", &sums.gross, cur);
        money(x, "cbc:AllowanceTotalAmount", &sums.allowances, cur);
        money(x, "cbc:ChargeTotalAmount", &sums.charges, cur);
        money(x, "cbc:PrepaidAmount", &sums.prepaid, cur);
        money(x, "cbc:PayableRoundingAmount", &sums.rounding, cur);
        money(x, "cbc:PayableAmount", &sums.due, cur);
    });
    for l in &e.lines {
        line(&mut x, l, cur, credit);
    }
    x.finish()
}
