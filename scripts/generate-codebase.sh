#!/usr/bin/env bash
set -euo pipefail

OUT_FILE="${1:-clipkey_codebase.txt}"

{
  echo "# clipkey codebase"
  echo "# Generated at: $(date -u +"%Y-%m-%dT%H:%M:%SZ")"
  echo ""

  for file in Cargo.toml .antigravity/RULES.md .antigravity/SKILLS.md MANUAL.md; do
    if [[ -f "$file" ]]; then
      echo "================================================================================"
      echo "FILE: $file"
      echo "================================================================================"
      cat "$file"
      echo ""
    fi
  done

  while IFS= read -r -d '' file; do
    echo "================================================================================"
    echo "FILE: $file"
    echo "================================================================================"
    cat "$file"
    echo ""
  done < <(find src scripts .github -type f 2>/dev/null | sort -z)
} > "$OUT_FILE"

echo "Generated $OUT_FILE ($(wc -l < "$OUT_FILE") lines)"
