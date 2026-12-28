#!/bin/bash
set -euo pipefail
output=$(realpath "$(dirname "$1")")/$(basename "$1")
cd "$(dirname "$0")/.."

cargo about generate --locked --fail --all-features --output-file "$output" packaging/notices.hbs
echo "Wrote $output"
