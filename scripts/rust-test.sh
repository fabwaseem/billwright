#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

# Rust tests with one job. Only the lines that matter are printed.
cd "$(dirname "$0")/../src-tauri" || exit 1
mkdir -p ../.fixtures
BILLWRIGHT_KEEP="$PWD/../.fixtures/overview.pdf" cargo test --lib "$@" >../.fixtures/test.log 2>&1
code=$?
grep -E "^error|^warning|panicked|FAILED|test result" -A9 ../.fixtures/test.log | head -170
exit $code
