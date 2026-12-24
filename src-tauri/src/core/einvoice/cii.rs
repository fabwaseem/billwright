// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! UN/CEFACT Cross Industry Invoice, D16B element names and order.

use super::model::*;
use super::xml::Xml;

fn date(x: &mut Xml, wrap: &'static str, v: &Txt) {
    if let Some(v) = v {
        x.group(wrap, |x| {
            x.attr(
                "udt:DateTimeString",
                &v.replace('-', ""),
                &[("format", "102")],
            )
        });
    }
}

fn address(x: &mut Xml, a: &EAddress) {
    x.group("ram:PostalTradeAddress", |x| {
        x.opt("ram:PostcodeCode", &a.postcode);
        x.opt("ram:LineOne", &a.line1);
        x.opt("ram:LineTwo", &a.line2);
        x.opt("ram:LineThree", &a.line3);
        x.opt("ram:CityName", &a.city);
        x.opt("ram:CountryID", &a.country);
        x.opt("ram:CountrySubDivisionName", &a.region);
    });
}

fn party(x: &mut Xml, name: &'static str, p: &EParty) {
    x.group(name, |x| {
        for id in p.ids.iter().filter(|i| i.scheme.is_none()) {
            x.text("ram:ID", &id.value);
        }
        for id in p.ids.iter() {
            if let Some(s) = &id.scheme {
                x.attr("ram:GlobalID", &id.value, &[("schemeID", s)]);
            }
        }
        x.opt("ram:Name", &p.name);
        x.opt("ram:Description", &p.legal_info);
        x.group("ram:SpecifiedLegalOrganization", |x| {
            if let Some(l) = &p.legal_id {
                x.attr(
                    "ram:ID",
                    &l.value,
                    &[("schemeID", l.scheme.as_deref().unwrap_or(""))],
                );
            }
            x.opt("ram:TradingBusinessName", &p.trading_name);
        });
        if let Some(c) = &p.contact {
            x.group("ram:DefinedTradeContact", |x| {
                x.opt("ram:PersonName", &c.name);
                x.group("ram:TelephoneUniversalCommunication", |x| {
                    x.opt("ram:CompleteNumber", &c.phone);
                });
                x.group("ram:EmailURIUniversalCommunication", |x| {
                    x.opt("ram:URIID", &c.email)
                });
            });
        }
        if let Some(a) = &p.address {
            address(x, a);
        }
        if let Some(e) = &p.endpoint {
            x.group("ram:URIUniversalCommunication", |x| {
                x.attr(
                    "ram:URIID",
                    &e.value,
                    &[("schemeID", e.scheme.as_deref().unwrap_or(""))],
                );
            });
        }
        for (id, scheme) in [(&p.vat_id, "VA"), (&p.tax_id, "FC")] {
            if let Some(id) = id {
                x.group("ram:SpecifiedTaxRegistration", |x| {
                    x.attr("ram:ID", id, &[("schemeID", scheme)]);
                });
            }
        }
    });
}

fn allowance(x: &mut Xml, a: &AllowanceCharge, header: bool) {
    x.group("ram:SpecifiedTradeAllowanceCharge", |x| {
        x.group("ram:ChargeIndicator", |x| {
            x.text("udt:Indicator", if a.charge { "true" } else { "false" });
        });
        x.opt("ram:CalculationPercent", &a.percent);
        x.opt("ram:BasisAmount", &a.base);
        x.opt("ram:ActualAmount", &a.amount);
        x.opt("ram:ReasonCode", &a.reason_code);
        x.opt("ram:Reason", &a.reason);
        if header {
            x.group("ram:CategoryTradeTax", |x| {
                x.text("ram:TypeCode", "VAT");
                x.opt("ram:CategoryCode", &a.category);
                x.opt("ram:RateApplicablePercent", &a.rate);
            });
        }
    });
}

fn period(x: &mut Xml, p: &Option<Period>) {
    if let Some(p) = p {
        x.group("ram:BillingSpecifiedPeriod", |x| {
            date(x, "ram:StartDateTime", &p.start);
            date(x, "ram:EndDateTime", &p.end);
        });
    }
}

fn line(x: &mut Xml, l: &ELine) {
    let unit = l.unit.as_deref().unwrap_or("");
    x.group("ram:IncludedSupplyChainTradeLineItem", |x| {
        x.group("ram:AssociatedDocumentLineDocument", |x| {
            x.opt("ram:LineID", &l.id);
            x.group("ram:IncludedNote", |x| x.opt("ram:Content", &l.note));
        });
        x.group("ram:SpecifiedTradeProduct", |x| {
            if let Some(s) = &l.standard_id {
                x.attr(
                    "ram:GlobalID",
                    &s.value,
                    &[("schemeID", s.scheme.as_deref().unwrap_or(""))],
                );
            }
            x.opt("ram:SellerAssignedID", &l.seller_item_id);
            x.opt("ram:BuyerAssignedID", &l.buyer_item_id);
            x.opt("ram:Name", &l.name);
            x.opt("ram:Description", &l.description);
        });
        x.group("ram:SpecifiedLineTradeAgreement", |x| {
            x.group("ram:BuyerOrderReferencedDocument", |x| {
                x.opt("ram:LineID", &l.order_line)
            });
            let base = |x: &mut Xml| {
                if let Some(q) = &l.base_quantity {
                    x.attr(
                        "ram:BasisQuantity",
                        q,
                        &[("unitCode", l.base_unit.as_deref().unwrap_or(""))],
                    );
                }
            };
            if l.gross_price.is_some() {
                x.group("ram:GrossPriceProductTradePrice", |x| {
                    x.opt("ram:ChargeAmount", &l.gross_price);
                    base(x);
                    if l.price_discount.is_some() {
                        x.group("ram:AppliedTradeAllowanceCharge", |x| {
                            x.group("ram:ChargeIndicator", |x| x.text("udt:Indicator", "false"));
                            x.opt("ram:ActualAmount", &l.price_discount);
                        });
                    }
                });
            }
            x.group("ram:NetPriceProductTradePrice", |x| {
                x.opt("ram:ChargeAmount", &l.price);
                base(x);
            });
        });
        x.group("ram:SpecifiedLineTradeDelivery", |x| {
            if let Some(q) = &l.quantity {
                x.attr("ram:BilledQuantity", q, &[("unitCode", unit)]);
            }
        });
        x.group("ram:SpecifiedLineTradeSettlement", |x| {
            x.group("ram:ApplicableTradeTax", |x| {
                x.text("ram:TypeCode", "VAT");
                x.opt("ram:CategoryCode", &l.category);
                x.opt("ram:RateApplicablePercent", &l.rate);
            });
            period(x, &l.period);
            for a in &l.allowances {
                allowance(x, a, false);
            }
            x.group("ram:SpecifiedTradeSettlementLineMonetarySummation", |x| {
                x.opt("ram:LineTotalAmount", &l.net);
            });
        });
    });
}

fn reference(x: &mut Xml, name: &'static str, id: &Txt) {
    x.group(name, |x| x.opt("ram:IssuerAssignedID", id));
}

pub fn write(e: &EInvoice) -> String {
    let mut x = Xml::new(
        "rsm:CrossIndustryInvoice",
        &[
            (
                "xmlns:rsm",
                "urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100",
            ),
            (
                "xmlns:ram",
                "urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100",
            ),
            (
                "xmlns:qdt",
                "urn:un:unece:uncefact:data:standard:QualifiedDataType:100",
            ),
            (
                "xmlns:udt",
                "urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100",
            ),
        ],
    );
    x.group("rsm:ExchangedDocumentContext", |x| {
        x.group(
            "ram:BusinessProcessSpecifiedDocumentContextParameter",
            |x| {
                x.opt("ram:ID", &e.business_process);
            },
        );
        x.group("ram:GuidelineSpecifiedDocumentContextParameter", |x| {
            x.opt("ram:ID", &e.specification_id);
        });
    });
    x.group("rsm:ExchangedDocument", |x| {
        x.opt("ram:ID", &e.number);
        x.opt("ram:TypeCode", &e.type_code);
        date(x, "ram:IssueDateTime", &e.issue_date);
        for n in &e.notes {
            x.group("ram:IncludedNote", |x| {
                x.text("ram:Content", &n.text);
                x.opt("ram:SubjectCode", &n.subject);
            });
        }
    });
    x.group("rsm:SupplyChainTradeTransaction", |x| {
        for l in &e.lines {
            line(x, l);
        }
        x.group("ram:ApplicableHeaderTradeAgreement", |x| {
            x.opt("ram:BuyerReference", &e.buyer_reference);
            if let Some(p) = &e.seller {
                party(x, "ram:SellerTradeParty", p);
            }
            if let Some(p) = &e.buyer {
                party(x, "ram:BuyerTradeParty", p);
            }
            if let Some(p) = &e.tax_representative {
                party(x, "ram:SellerTaxRepresentativeTradeParty", p);
            }
            reference(
                x,
                "ram:SellerOrderReferencedDocument",
                &e.sales_order_reference,
            );
            reference(x, "ram:BuyerOrderReferencedDocument", &e.order_reference);
            reference(x, "ram:ContractReferencedDocument", &e.contract_reference);
        });
        delivery(x, e);
        settlement(x, e);
    });
    x.finish()
}

fn delivery(x: &mut Xml, e: &EInvoice) {
    // The element is mandatory in the schema even when there is nothing to say.
    let Some(d) = &e.delivery else {
        x.empty("ram:ApplicableHeaderTradeDelivery");
        return;
    };
    x.group("ram:ApplicableHeaderTradeDelivery", |x| {
        x.group("ram:ShipToTradeParty", |x| {
            x.opt("ram:Name", &d.name);
            if let Some(a) = &d.address {
                address(x, a);
            }
        });
        x.group("ram:ActualDeliverySupplyChainEvent", |x| {
            date(x, "ram:OccurrenceDateTime", &d.date);
        });
    });
}

fn settlement(x: &mut Xml, e: &EInvoice) {
    let currency = e.currency.as_deref().unwrap_or("");
    x.group("ram:ApplicableHeaderTradeSettlement", |x| {
        for p in &e.payments {
            x.opt("ram:CreditorReferenceID", &p.creditor_id);
        }
        x.opt("ram:PaymentReference", &e.remittance);
        x.opt("ram:TaxCurrencyCode", &e.tax_currency);
        x.opt("ram:InvoiceCurrencyCode", &e.currency);
        x.group("ram:PayeeTradeParty", |x| x.opt("ram:Name", &e.payee_name));
        for p in &e.payments {
            x.group("ram:SpecifiedTradeSettlementPaymentMeans", |x| {
                x.opt("ram:TypeCode", &p.code);
                x.opt("ram:Information", &p.text);
                x.group("ram:PayerPartyDebtorFinancialAccount", |x| {
                    x.opt("ram:IBANID", &p.debited_iban);
                });
                x.group("ram:PayeePartyCreditorFinancialAccount", |x| {
                    x.opt("ram:IBANID", &p.iban);
                    x.opt("ram:AccountName", &p.account_name);
                });
                x.group("ram:PayeeSpecifiedCreditorFinancialInstitution", |x| {
                    x.opt("ram:BICID", &p.bic);
                });
            });
        }
        for b in &e.breakdown {
            x.group("ram:ApplicableTradeTax", |x| {
                x.opt("ram:CalculatedAmount", &b.tax);
                x.text("ram:TypeCode", "VAT");
                x.opt("ram:ExemptionReason", &b.reason);
                x.opt("ram:BasisAmount", &b.taxable);
                x.opt("ram:CategoryCode", &b.category);
                x.opt("ram:ExemptionReasonCode", &b.reason_code);
                x.opt("ram:RateApplicablePercent", &b.rate);
            });
        }
        period(x, &e.period);
        for a in &e.allowances {
            allowance(x, a, true);
        }
        x.group("ram:SpecifiedTradePaymentTerms", |x| {
            x.opt("ram:Description", &e.terms);
            date(x, "ram:DueDateDateTime", &e.due_date);
            for p in &e.payments {
                x.opt("ram:DirectDebitMandateID", &p.mandate);
            }
        });
        if let Some(t) = &e.totals {
            x.group("ram:SpecifiedTradeSettlementHeaderMonetarySummation", |x| {
                x.opt("ram:LineTotalAmount", &t.lines);
                x.opt("ram:ChargeTotalAmount", &t.charges);
                x.opt("ram:AllowanceTotalAmount", &t.allowances);
                x.opt("ram:TaxBasisTotalAmount", &t.net);
                if let Some(v) = &t.tax {
                    x.attr("ram:TaxTotalAmount", v, &[("currencyID", currency)]);
                }
                if let (Some(v), Some(c)) = (&t.tax_accounting, &e.tax_currency) {
                    x.attr("ram:TaxTotalAmount", v, &[("currencyID", c)]);
                }
                x.opt("ram:RoundingAmount", &t.rounding);
                x.opt("ram:GrandTotalAmount", &t.gross);
                x.opt("ram:TotalPrepaidAmount", &t.prepaid);
                x.opt("ram:DuePayableAmount", &t.due);
            });
        }
        for p in &e.preceding {
            x.group("ram:InvoiceReferencedDocument", |x| {
                x.opt("ram:IssuerAssignedID", &p.number);
                if let Some(d) = &p.date {
                    x.group("ram:FormattedIssueDateTime", |x| {
                        x.attr(
                            "qdt:DateTimeString",
                            &d.replace('-', ""),
                            &[("format", "102")],
                        );
                    });
                }
            });
        }
    });
}
