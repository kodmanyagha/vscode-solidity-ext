#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")"

VSC=solidity-lsp-vsc
RS=solidity-lsp-rs
BRANCH=main
REMOTE=origin

die() { echo "error: $*" >&2; exit 1; }

current() { node -p "require('./$VSC/package.json').version"; }

usage() {
  cat <<EOF
usage:
  ./tag.sh                     show the current version
  ./tag.sh up <x.y.z>          set the version, commit, tag v<x.y.z> and push
  ./tag.sh push "<message>"    commit every change to $BRANCH and push
EOF
}

need_repo() {
  git rev-parse --is-inside-work-tree >/dev/null 2>&1 || die "not a git repository"
  local branch
  branch=$(git rev-parse --abbrev-ref HEAD)
  [ "$branch" = "$BRANCH" ] || die "on branch '$branch', switch to '$BRANCH' first"
}

show() {
  echo "version: $(current)"
  if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    local tag
    tag=$(git describe --tags --abbrev=0 2>/dev/null || true)
    echo "last tag: ${tag:-none}"
  fi
}

up() {
  local next=${1:-}
  [ -n "$next" ] || die "missing version, e.g. ./tag.sh up 0.1.1"
  next=${next#v}
  [[ "$next" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || die "'$next' is not a version like 1.2.3"

  need_repo
  [ -z "$(git status --porcelain)" ] || die "working tree has changes, run ./tag.sh push \"...\" first"

  local now
  now=$(current)
  [ "$next" != "$now" ] || die "version is already $now"
  [ "$(printf '%s\n%s\n' "$now" "$next" | sort -V | tail -1)" = "$next" ] || die "$next is lower than $now"
  git rev-parse -q --verify "refs/tags/v$next" >/dev/null && die "tag v$next already exists"
  if git ls-remote --exit-code --tags "$REMOTE" "v$next" >/dev/null 2>&1; then
    die "tag v$next already exists on $REMOTE"
  fi

  (cd "$VSC" && npm version "$next" --no-git-tag-version >/dev/null)
  sed -i '/^\[workspace.package\]/,/^\[/ s/^version = ".*"/version = "'"$next"'"/' "$RS/Cargo.toml"
  (cd "$RS" && { cargo metadata --format-version 1 --offline >/dev/null 2>&1 || cargo metadata --format-version 1 >/dev/null; })

  grep -q "^## $next" "$VSC/CHANGELOG.md" || echo "warning: $VSC/CHANGELOG.md has no '## $next' section"

  git add "$VSC/package.json" "$VSC/package-lock.json" "$RS/Cargo.toml" "$RS/Cargo.lock"
  git commit -m "Release v$next"
  git tag -a "v$next" -m "v$next"
  git push "$REMOTE" "$BRANCH"
  git push "$REMOTE" "v$next"
  echo "released v$next ($now -> $next)"
}

push() {
  local message=${1:-}
  [ -n "$message" ] || die "missing commit message, e.g. ./tag.sh push \"fix hover\""
  need_repo
  git add -A
  if git diff --cached --quiet; then
    echo "nothing to commit"
  else
    git commit -m "$message"
  fi
  git push "$REMOTE" "$BRANCH"
}

case "${1:-}" in
  "") show ;;
  up) up "${2:-}" ;;
  push) push "${2:-}" ;;
  -h|--help|help) usage ;;
  *) usage; exit 1 ;;
esac
