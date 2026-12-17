#!/usr/bin/env bash
# Build or preview the documentation book.
#
#   scripts/docs.sh          serve the book at http://localhost:3000 and open it;
#                            pages reload when a file under docs/ changes
#   scripts/docs.sh build    build the book into target/book
#
# Needs mdBook: https://rust-lang.github.io/mdBook/guide/installation.html
#
# The requirements index and the table of contents are generated first. Run
# this script again after adding or renaming a requirement file: the preview
# reloads edited pages by itself, but does not regenerate those two files.
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v mdbook >/dev/null; then
  echo "error: mdbook is not installed (cargo install mdbook --locked)" >&2
  exit 1
fi

python3 scripts/requirements_index.py
python3 scripts/check_links.py

case "${1:-serve}" in
  serve) mdbook serve docs --open ;;
  build)
    # The HTML renderer clears the destination before rendering it.
    mdbook build docs
    python3 -B scripts/check_book.py
    echo "Built target/book/index.html"
    ;;
  *) echo "usage: scripts/docs.sh [serve|build]" >&2; exit 2 ;;
esac
