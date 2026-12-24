#!/usr/bin/env sh
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

# Fetch the text test cases CEN and KoSIT publish next to their rules (EUPL 1.2 / Apache 2.0).
# They are used by `cargo test official` only and are never shipped. No program is downloaded.
set -e
export MSYS_NO_PATHCONV=1
cd "$(dirname "$0")/.."
mkdir -p .fixtures/official && cd .fixtures/official
get() {
  [ -d "$3" ] || git clone -q --depth 1 --branch "$2" --filter=blob:none --sparse "https://github.com/$1" "$3"
  dir=$3; shift 3
  git -C "$dir" sparse-checkout set --no-cone "$@"
}
get ConnectingEurope/eInvoicing-EN16931 validation-1.3.17 cen ubl/examples/ cii/examples/ test/
get itplr-kosit/xrechnung-schematron v2.6.0 xr test/instances/
