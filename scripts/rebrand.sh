#!/usr/bin/env bash
# Maps an upstream Isle checkout onto the Cutie names: org.cutefish.Cutie on D-Bus,
# cutied / cutie-shelf / cutie-whisper as programs, and ~/.{config,data,cache}/cutie on disk.
# Idempotent, and safe to re-run after `git pull` of a new upstream version.
#
# Upstream attribution is deliberately left alone: the SPDX headers and "Copyright (C) zickrian"
# lines name the original author and stay, as GPL-3.0-or-later requires.
set -euo pipefail

cd "$(dirname "$0")/.."

EXCLUDE=( -not -path './.git/*' -not -name 'Cargo.lock'
          -not -name 'rebrand.sh' )   # this script holds the patterns themselves
EXCLUDE+=( -not -name 'CHANGELOG.md' -not -name 'LICENSE' -not -name '*.png' -not -name '*.webp'
           -not -name '*.ico' -not -name '*.ttf' -not -name '*.jpg' )

# Longest first. The daemon's bus name drops its ".Daemon" suffix, so it goes before the rule that
# rewrites the interface names, which keep their suffix.
RULES=(
  's|io\.github\.zickrian\.isle\.Daemon|org.cutefish.Cutie|g'
  's|io\.github\.zickrian\.isle|org.cutefish.Cutie|g'
  's|/io/github/zickrian/isle|/org/cutefish/Cutie|g'
  's|github\.com/zickrian/isle|github.com/mockifylab/cutie|g'
  's|zickrian/isle|mockifylab/cutie|g'
  's|zickrian\.Isle|mockifylab.Cutie|g'
  's|zickrian\.isle|mockifylab.cutie|g'
  's|isle@zickrian\.github\.io|cutie@mockifylab.github.io|g'
  's|isle@zickrian|cutie@mockifylab|g'
  # Plain substrings, no \b: the brand is also an identifier prefix (isled, isle-charge-limit,
  # isleIsland). Every "isle" in this tree is the brand; no English word contains it.
  's|isled|cutied|g'
  's|Isled|Cutied|g'
  's|ISLED|CUTIED|g'
  's|isle|cutie|g'
  's|Isle|Cutie|g'
  's|ISLE|CUTIE|g'
)

EXTS=(rs js mjs md toml sh yml yaml txt nix css json xml service py svg SRCINFO)
PRED=( \( -name '.editorconfig' -o -name '.gitignore' )
for e in "${EXTS[@]}"; do PRED+=( -o -name "*.$e" ); done
PRED+=( \) )

mapfile -d '' -t FILES < <(find . -type f "${EXCLUDE[@]}" "${PRED[@]}" -print0)

changed=0
for f in "${FILES[@]}"; do
    grep -qil 'isle' "$f" 2>/dev/null || continue
    for r in "${RULES[@]}"; do
        sed -i "$r" "$f"
    done
    changed=$((changed + 1))
done
echo "rewrote $changed files"

# Renames follow the rewrite, so each file's own text already points at its new name.
for d in crates/isle-*; do
    [ -d "$d" ] && git mv "$d" "${d/isle-/cutie-}"
done
mapfile -d '' -t OLD < <(git ls-files -z | grep -zi isle)
for f in "${OLD[@]}"; do
    new="$(echo "$f" | sed -e 's|io\.github\.zickrian\.isle|org.cutefish.Cutie|g' -e 's|isled|cutied|g' -e 's|isle|cutie|g' -e 's|Isle|Cutie|g')"
    [ "$f" = "$new" ] || { mkdir -p "$(dirname "$new")"; git mv "$f" "$new"; }
done

echo "next: cargo build regenerates Cargo.lock for the renamed packages"
