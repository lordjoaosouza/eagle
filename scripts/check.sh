#!/bin/bash
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

swift_sources=(mobile/modules/eagle/ios mobile/targets packaging docs/mockups)
shell_scripts=(packaging/*.sh scripts/*.sh)
prose=(README.md CHANGELOG.md docs mobile/README.md mobile/AGENTS.md)

steps=(version format lint test oldest-rust dependencies mobile scripts workflows prose)
if [[ "$(uname)" == Darwin ]]; then
  steps+=(swift)
fi

usage() {
  cat <<END
Runs the checks of the CI on this computer.

  scripts/check.sh              every check this system can run: ${steps[*]}
  scripts/check.sh lint test    only these

On a Mac, the tools beyond Rust, Node and Xcode come from Homebrew:
  brew install actionlint cargo-deny shellcheck shfmt typos-cli zizmor
END
}

oldest_rust() {
  sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml
}

run_step() {
  set -e
  case "$1" in
    version)
      scripts/version.py check
      ;;
    format)
      cargo fmt --check
      ;;
    lint)
      cargo clippy --all-targets --locked -- -D warnings
      cargo clippy --all-targets --all-features --locked -- -D warnings
      ;;
    test)
      cargo test --all-features --locked
      ;;
    oldest-rust)
      CARGO_TARGET_DIR=target/oldest cargo "+$(oldest_rust)" check --all-targets --all-features --locked
      ;;
    dependencies)
      cargo deny --locked check -D warnings
      npm --prefix mobile audit --omit=dev --audit-level=high
      scripts/npm_licenses.py
      ;;
    mobile)
      npm --prefix mobile run check
      npm --prefix mobile run lint
      ;;
    swift)
      swift format lint --strict --recursive "${swift_sources[@]}"
      swift test --package-path mobile/modules/eagle/ios
      ;;
    scripts)
      shellcheck "${shell_scripts[@]}"
      shfmt --diff --indent 2 --case-indent "${shell_scripts[@]}"
      node --input-type=module --check <packaging/gnome/extension.js
      ;;
    workflows)
      actionlint
      zizmor --offline --quiet .github
      ;;
    prose)
      typos "${prose[@]}"
      ;;
    *)
      usage >&2
      return 2
      ;;
  esac
}

if [[ "${1:-}" == --help ]]; then
  usage
  exit
fi
if (($#)); then
  steps=("$@")
fi

failed=()
for step in "${steps[@]}"; do
  echo "== $step"
  (run_step "$step")
  result=$?
  if ((result)); then
    failed+=("$step")
  fi
done

if ((${#failed[@]})); then
  echo "Failed: ${failed[*]}" >&2
  exit 1
fi
echo "All good: ${steps[*]}"
