#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

# Starts the real app on test data only, with a debugging port for Playwright.
set -e
cd "$(dirname "$0")/.."
root="$(cygpath -w "$PWD")"
export BILLWRIGHT_DATA_DIR="$root\\.fixtures\\app"
export WEBVIEW2_USER_DATA_FOLDER="$root\\.fixtures\\webview"
export WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9338"
mkdir -p .fixtures/app .fixtures/webview
exec pnpm tauri dev
