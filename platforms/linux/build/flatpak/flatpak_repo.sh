#!/usr/bin/env bash
# flatpak_repo.sh update <repo dir> <bundle .flatpak>... --key <secret key file>
# Imports the bundles (one per architecture) into the signed ostree repository <repo dir> (created when absent), rebuilds the summary with
# static deltas, prunes old commits, and writes meshtown.flatpakrepo and <app id>.flatpakref next to <repo dir>.
# The key goes into a temporary GNUPGHOME. Without a key file the script exits with 1 and touches nothing.
set -euo pipefail

app_id="io.github.mesh_town.MeshTown"
branch="stable"
pages="https://mesh-town.github.io/meshtown-dist"
repo_url="$pages/linux/flatpak/repo/"
flathub="https://dl.flathub.org/repo/flathub.flatpakrepo"

usage() {
  echo "usage: flatpak_repo.sh update <repo dir> <bundle .flatpak>... --key <secret key file>" >&2
  exit 2
}

[ "$#" -ge 1 ] && [ "$1" = update ] || usage
shift
[ "$#" -ge 4 ] || usage
args=("$@")
[ "${args[$#-2]}" = --key ] || usage
repo="$1"
key="${args[$#-1]}"
bundles=("${args[@]:1:$#-3}")

if [ ! -f "$key" ]; then
  echo "flatpak_repo.sh: needs a key file (--key); the repository is never published unsigned" >&2
  exit 1
fi
for bundle in "${bundles[@]}"; do
  if [ ! -f "$bundle" ]; then
    echo "flatpak_repo.sh: no bundle: $bundle" >&2
    exit 1
  fi
done

if [ -d "$repo" ] && [ ! -f "$repo/config" ]; then
  echo "flatpak_repo.sh: not an ostree repository: $repo" >&2
  exit 1
fi

home="$(mktemp -d)"
trap 'gpgconf --homedir "$home" --kill gpg-agent > /dev/null 2>&1 || true; rm -rf "$home"' EXIT
chmod 700 "$home"
gpg --homedir "$home" --batch --quiet --import "$key"
ids="$(gpg --homedir "$home" --batch --with-colons --list-secret-keys | awk -F: '$1 == "fpr" { print $10; exit }')"
if [ -z "$ids" ]; then
  echo "flatpak_repo.sh: no secret key in $key" >&2
  exit 1
fi
id="$ids"
sign_id="--gpg-sign=$id"
sign_home="--gpg-homedir=$home"

if [ ! -d "$repo" ]; then
  mkdir -p "$(dirname "$repo")"
  ostree init --mode=archive-z2 --repo="$repo"
fi
# git does not keep empty folders; ostree needs them.
for d in refs/heads refs/remotes refs/mirrors tmp state extensions objects; do mkdir -p "$repo/$d"; done
for bundle in "${bundles[@]}"; do
  flatpak build-import-bundle "$sign_id" "$sign_home" "$repo" "$bundle"
done
flatpak build-update-repo "$sign_id" "$sign_home" --generate-static-deltas --prune --prune-depth=1 "$repo"

gpgkey="$(gpg --homedir "$home" --batch --export "$id" | base64 | tr -d '\n')"
out="$(dirname "$repo")"
cat > "$out/meshtown.flatpakrepo" <<EOF
[Flatpak Repo]
Title=Mesh Town
Url=$repo_url
Homepage=https://github.com/mesh-town/meshtown
Icon=$pages/linux/meshtown.svg
DefaultBranch=$branch
GPGKey=$gpgkey
EOF
cat > "$out/$app_id.flatpakref" <<EOF
[Flatpak Ref]
Title=Mesh Town
Name=$app_id
Branch=$branch
Url=$repo_url
IsRuntime=false
GPGKey=$gpgkey
RuntimeRepo=$flathub
EOF
