#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# License-Overlay: NCTO-1.0
#desc           :Builds the review page, installs the photo-triage-tool binary with cargo, and downloads the
#                content-tagging model, checking each model file against its pinned SHA-256.
#===============================================================================

set -euo pipefail

readonly MODEL=google/siglip-base-patch16-224
readonly REVISION=7fd15f0689c79d79e38b1c2e2e2370a7bf2761ed
readonly -A CHECKSUMS=(
  [config.json]=cd85b3d28829722820bcb89a2cfbb4160e55fd359249a3044da724166a8d9688
  [tokenizer.json]=c6e405cb7c670d56636a9402c81023a55bc6c3c53d89cf02b92f5c5005bfe920
  [model.safetensors]=2c63cb7d1f2e95ba501893cbb8faeb4ea9a3af295498d35097126228659c2af8
)

die() {
  printf '%s\n' "$@" >&2
  exit 1
}

require() {
  local missing=() program
  for program in "$@"; do
    command -v "$program" > /dev/null || missing+=("$program")
  done
  ((${#missing[@]} == 0)) || die "missing programs: ${missing[*]}"
}

build() {
  npm --prefix web ci --silent
  npm --prefix web run --silent build > /dev/null
  cargo install --locked --path .
}

# Whether the file exists with the expected SHA-256.
verified() {
  local file=$1 expected=$2
  [[ -f $file ]] && [[ $(sha256sum -- "$file") == "$expected "* ]]
}

fetch_model() {
  local dir=$1 name url
  mkdir -p -- "$dir" || die "cannot create $dir"
  for name in "${!CHECKSUMS[@]}"; do
    if verified "$dir/$name" "${CHECKSUMS[$name]}"; then
      continue
    fi
    url="https://huggingface.co/$MODEL/resolve/$REVISION/$name"
    printf 'downloading %s\n' "$name"
    curl --fail --location --silent --show-error --output "$dir/$name.part" -- "$url" ||
      die "downloading $url failed"
    verified "$dir/$name.part" "${CHECKSUMS[$name]}" ||
      die "$name does not match its pinned SHA-256; it stays at $dir/$name.part"
    mv -- "$dir/$name.part" "$dir/$name" || die "cannot move $name into $dir"
  done
  printf 'tagging model in %s\n' "$dir"
}

main() {
  local root
  root=$(CDPATH="" cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
  cd -- "$root"
  require npm cargo curl sha256sum exiftool ffmpeg
  build
  fetch_model "${XDG_CACHE_HOME:-$HOME/.cache}/photo-triage-tool/models/siglip-base-patch16-224"
  printf 'next: photo-triage-tool init\n'
}

main "$@"
