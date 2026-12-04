#!/usr/bin/env bash
# publish.sh <src-dir> <version>
# Publishes builds as one orphan commit on branch main of the distribution repository (force push: the history is not
# kept). <src-dir> holds folders per system (macos, windows, linux, android) with files <stem>-<version>.<ext>. The
# folders present in <src-dir> are updated: each file is stored as <stem>.<ext>, without a version in the name, and the
# versioned copies left by earlier publications are removed from every folder. The other folders are taken from the
# current main of the repository unchanged. Earlier versions live in the releases of the repository. Every folder gets
# SHA256SUMS and README.md; the root gets README.md and version.txt.
# A folder linux/debian/ in <src-dir> is an apt repository: its packages go to pool/, dists/ is rebuilt and signed
# with the key file MESHTOWN_APT_KEY (required then; MESHTOWN_APT_PUBKEY overrides the public key). Without it in
# <src-dir>, linux/debian/ comes from the current main. A file linux/flatpak/*.flatpak in <src-dir> is a Flatpak bundle (one per architecture):
# they go into the signed ostree repository linux/flatpak/repo/ of the repository (the key file MESHTOWN_APT_KEY is
# required then; a failed update leaves linux/flatpak/ as it was), and the bundle itself is not stored. Without it, linux/flatpak/ comes from the current main. The root gets an empty .nojekyll: Pages serves the tree as is.
# The ssh key, if any, comes from GIT_SSH_COMMAND of the caller; the repository URL can be overridden with
# MESHTOWN_DIST_PUBLISH_URL.
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: publish.sh <src-dir> <version>" >&2
  exit 2
fi
src="$1" version="$2"
url="${MESHTOWN_DIST_PUBLISH_URL:-git@github.com:mesh-town/meshtown-dist.git}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
deb_keep=4
folders="macos windows linux android"
# shellcheck source=lib.sh
. "$here/lib.sh"

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "publish.sh: bad version: $version" >&2
  exit 2
fi
for d in "$src"/*/; do
  d="${d%/}"
  case " $folders " in
    *" ${d##*/} "*) ;;
    *) echo "publish.sh: unknown folder in $src: ${d##*/}" >&2; exit 1 ;;
  esac
done

deb_src="$src/linux/debian"
if [ -d "$deb_src" ]; then
  if [ -z "${MESHTOWN_APT_KEY:-}" ] || [ ! -f "$MESHTOWN_APT_KEY" ]; then
    echo "publish.sh: $deb_src needs MESHTOWN_APT_KEY (a key file); the apt repository is never published unsigned" >&2
    exit 1
  fi
fi

flatpak_src=()
for f in "$src"/linux/flatpak/*.flatpak; do
  if [ -f "$f" ]; then flatpak_src+=("$f"); fi
done
if [ "${#flatpak_src[@]}" -gt 0 ]; then
  if [ -z "${MESHTOWN_APT_KEY:-}" ] || [ ! -f "$MESHTOWN_APT_KEY" ]; then
    echo "publish.sh: ${flatpak_src[0]} needs MESHTOWN_APT_KEY (a key file); the Flatpak repository is never published unsigned" >&2
    exit 1
  fi
fi

work="$(mktemp -d)"
prev="$(mktemp -d)"
trap 'rm -rf "$work" "$prev"' EXIT
# An empty repository has no main yet; any other failure of ls-remote or clone stops the script.
heads="$(git ls-remote --heads "$url" main)"
if [ -n "$heads" ]; then
  git clone -q --depth 1 --branch main "$url" "$prev/repo"
  rm -rf "$prev/repo/.git"
  cp -R "$prev/repo/." "$work/"
fi
for folder in $folders; do
  if [ -d "$work/$folder" ]; then strip_versions "$work/$folder"; fi
done

published=0
for folder in $folders; do
  if [ -d "$src/$folder" ]; then
    mkdir -p "$work/$folder"
    count=0
    for f in "$src/$folder"/*-"$version".*; do
      if [ -f "$f" ]; then
        name="${f##*/}"
        if [[ "$name" =~ $dist_name_re ]]; then name="${BASH_REMATCH[1]}.${BASH_REMATCH[3]}"; fi
        cp "$f" "$work/$folder/$name"
        count=$((count + 1))
      fi
    done
    if [ "$count" -eq 0 ]; then
      echo "publish.sh: no files for $version in $src/$folder" >&2
      exit 1
    fi
    if [ "$folder" = linux ]; then
      cp "$here/../../../platforms/linux/build/user-install/install.sh" "$work/linux/install.sh"
      cp "$here/../../../platforms/linux/build/user-install/meshtown.svg" "$work/linux/meshtown.svg"
    fi
    published=$((published + 1))
    write_sums "$work/$folder"
    files_table "$work/$folder" "$folder" > "$prev/table"
    render "$here/templates/$folder.md.in" "$version" "$prev/table" > "$work/$folder/README.md"
  fi
done
if [ -d "$deb_src" ]; then
  deb_args=("$work/linux/debian" "$deb_src" --keep "$deb_keep" --key "$MESHTOWN_APT_KEY")
  if [ -n "${MESHTOWN_APT_PUBKEY:-}" ]; then deb_args+=(--pubkey "$MESHTOWN_APT_PUBKEY"); fi
  python3 "$here/../../../platforms/linux/build/debian/apt_repo.py" update "${deb_args[@]}"
  write_sums "$work/linux/debian"
  deb_table "$work/linux/debian" "$dist_pages_url/linux/debian" > "$prev/table"
  render "$here/templates/debian.md.in" "$version" "$prev/table" > "$work/linux/debian/README.md"
fi
if [ "${#flatpak_src[@]}" -gt 0 ]; then
  # The update runs in a copy: a failure leaves linux/flatpak/ as it was and does not stop the other systems.
  flatpak_repo="${MESHTOWN_FLATPAK_REPO_SCRIPT:-$here/../../../platforms/linux/build/flatpak/flatpak_repo.sh}"
  rm -rf "$prev/flatpak"
  mkdir -p "$prev/flatpak"
  if [ -d "$work/linux/flatpak/repo" ]; then cp -R "$work/linux/flatpak/repo" "$prev/flatpak/repo"; fi
  if "$flatpak_repo" update "$prev/flatpak/repo" "${flatpak_src[@]}" --key "$MESHTOWN_APT_KEY"; then
    rm -rf "$work/linux/flatpak"
    mkdir -p "$work/linux"
    cp -R "$prev/flatpak" "$work/linux/flatpak"
  else
    echo "publish.sh: the Flatpak repository is not updated; linux/flatpak/ is left as it was" >&2
  fi
fi
if [ "$published" -eq 0 ]; then
  echo "publish.sh: $src has no system folders" >&2
  exit 1
fi
printf '%s\n' "$version" > "$work/version.txt"
: > "$work/.nojekyll"
render "$here/templates/root.md.in" "$version" /dev/null > "$work/README.md"

cd "$work"
export TZ=UTC
export GIT_AUTHOR_NAME="Mesh Town" GIT_AUTHOR_EMAIL="340663027+mesh-town@users.noreply.github.com"
export GIT_COMMITTER_NAME="Mesh Town" GIT_COMMITTER_EMAIL="340663027+mesh-town@users.noreply.github.com"
git init -q -b main .
git add -A -f .
git -c commit.gpgsign=false commit -q -m "meshtown $version"
git push -q --force "$url" HEAD:main
echo "publish.sh: pushed meshtown $version"
