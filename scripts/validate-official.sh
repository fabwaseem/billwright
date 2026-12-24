#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

# Runs the official KoSIT validator over the XML files that `cargo test` leaves in
# .fixtures/out/xml, and Mustang (which includes veraPDF) over the PDFs in .fixtures/out.
# The validators are test tools and are not part of the app. See docs/COMPLIANCE.md.
set -u
cd "$(dirname "$0")/../.fixtures/validators" || exit 1
rm -rf rep && mkdir -p rep
# The tool also reads stdin when it is not a terminal, so give it one of the files.
java -jar kosit/validator.jar -s config/scenarios.xml -r config -o rep ../out/xml/*.xml < ../out/xml/domestic-En16931-Cii.xml > rep/kosit.txt 2>&1 &
for f in ../out/*.pdf; do
  b=$(basename "$f" .pdf)
  java -Xmx1g -jar mustang/mustang.jar --action validate --source "$f" > "rep/$b.xml" 2> "rep/$b.err" &
done
wait
grep -E "Acceptable|Rejected|Processing [0-9]|accept|reject" rep/kosit.txt | tail -8
for f in ../out/*.pdf; do
  b=$(basename "$f" .pdf)
  echo "$b: $(grep -o 'isCompliant="[a-z]*"' "rep/$b.xml" | head -1) $(grep -o 'Parsed PDF:[a-z]* XML:[a-z]*' "rep/$b.err")"
done
