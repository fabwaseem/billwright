# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""Breaks good files on purpose and checks that the official validators refuse every one.
Run after `cargo test`. Results: .fixtures/broken/"""
import re, shutil, subprocess, pathlib

root = pathlib.Path(__file__).resolve().parent.parent / ".fixtures"
src, out, tools = root / "out/xml", root / "broken", root / "validators"
if out.exists():
    shutil.rmtree(out)
(out / "rep").mkdir(parents=True)

CII = {
    "wrong-total": (r"(<ram:GrandTotalAmount>)[^<]+", r"\g<1>1.00"),
    "wrong-vat": (r"(<ram:CalculatedAmount>)[^<]+", r"\g<1>0.01"),
    "no-number": (r"(<rsm:ExchangedDocument>\s*<ram:ID>)[^<]+", r"\g<1>"),
    "no-seller-name": (r"(<ram:SellerTradeParty>.*?)<ram:Name>[^<]+</ram:Name>", r"\1"),
    "bad-currency": (r"(<ram:InvoiceCurrencyCode>)[^<]+", r"\g<1>XXQ"),
    "bad-unit": (r'unitCode="[^"]+"', 'unitCode="QQQQ"'),
    "schema": (r"<ram:SellerTradeParty>", r"<ram:Nonsense/><ram:SellerTradeParty>"),
}
UBL = {
    "wrong-total": (r"(<cbc:TaxInclusiveAmount[^>]*>)[^<]+", r"\g<1>1.00"),
    "wrong-vat": (r"(<cac:TaxSubtotal>.*?<cbc:TaxAmount[^>]*>)[^<]+", r"\g<1>0.01"),
    "no-number": (r"<cbc:ID>[^<]+</cbc:ID>", ""),
    "no-seller-name": (r"(<cac:AccountingSupplierParty>.*?)<cac:PartyLegalEntity>.*?</cac:PartyLegalEntity>", r"\1"),
    "bad-currency": (r"(<cbc:DocumentCurrencyCode>)[^<]+", r"\g<1>XXQ"),
    "bad-unit": (r'unitCode="[^"]+"', 'unitCode="QQQQ"'),
    "schema": (r"<cac:AccountingSupplierParty>", r"<cbc:Nonsense/><cac:AccountingSupplierParty>"),
}
files = []
for base in sorted(src.glob("domestic-*.xml")):
    text = base.read_text(encoding="utf-8")
    for name, (find, put) in (CII if "Cii" in base.name else UBL).items():
        broken, n = re.subn(find, put, text, count=1, flags=re.S)
        assert n == 1 and broken != text, (base.name, name)
        f = out / f"{base.stem}--{name}.xml"
        f.write_text(broken, encoding="utf-8")
        files.append(f)

run = lambda *a, stdin=None: subprocess.run(["java", *map(str, a)], capture_output=True, text=True, stdin=stdin, encoding="utf-8", errors="replace")
with open(files[0], "rb") as one:  # the tool reads stdin too
    r = run("-jar", tools / "kosit/validator.jar", "-s", tools / "config/scenarios.xml", "-r", tools / "config", "-o", out / "rep", *files, stdin=one)
left = []
for f in files:
    rep = (out / "rep" / f"{f.stem}-report.xml").read_text(encoding="utf-8", errors="replace")
    codes = sorted(set(re.findall(r'code="((?:BR|PEPPOL|cvc)[^"]*)"', rep)))
    refused = "accept>" not in rep
    if not refused:
        left.append(f"{f.name}: reported as {codes}, but only as a warning")
    assert codes, f"{f.name}: nothing was reported"
print(f"{len(files)} broken XML files: {len(files) - len(left)} refused, all reported.", *left, sep="\n  ")

good = (root / "out/engraved-de.pdf").read_bytes()
pdfs = {
    "no-pdfa-id": re.sub(rb"pdfaid:part(=\"|>)3", rb"pdfaid:part\g<1>9", good, count=1),
    "font-not-embedded": good.replace(b"/FontFile3", b"/FontFilX3").replace(b"/FontFile2", b"/FontFilX2"),
    "no-attachment-link": good.replace(b"/AFRelationship", b"/AFRelationshiX", 1),
}
for name, data in pdfs.items():
    assert data != good, name
    f = out / f"{name}.pdf"
    f.write_bytes(data)
    r = run("-Xmx1g", "-jar", tools / "mustang/mustang.jar", "--action", "validate", "--source", f)
    print(f"{name}.pdf:", *re.findall(r'isCompliant="\w+"', r.stdout)[:1], *re.findall(r"Parsed PDF:\w+ XML:\w+", r.stdout + r.stderr)[:1])
