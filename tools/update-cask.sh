#!/bin/sh
# Updates Casks/vikey.rb in the Homebrew tap vnntsu/homebrew-tap to a release.
#
# Usage: tools/update-cask.sh VERSION
#
# The script downloads ViKey-VERSION.zip from the GitHub Release vVERSION and
# computes its SHA-256. To use a local zip instead, set ZIP=path. The zip
# must be the same file as the release asset. Then the script renders
# packaging/vikey.rb.template into a temporary clone of the tap, commits
# "Update vikey to VERSION" and pushes.
#
# It needs gh with push access to the tap. Log in with `gh auth login`, or
# set GH_TOKEN.
set -eu

REPO=vnntsu/vikey
TAP=vnntsu/homebrew-tap

if [ $# -ne 1 ]; then
	echo "Usage: $0 VERSION" >&2
	exit 2
fi
VERSION=${1#v}
case $VERSION in
'' | *[!0-9A-Za-z.-]*)
	echo "Bad version: $1" >&2
	exit 2
	;;
esac

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

if [ -z "${ZIP:-}" ]; then
	gh release download "v$VERSION" --repo "$REPO" \
		--pattern "ViKey-$VERSION.zip" --dir "$WORK"
	ZIP="$WORK/ViKey-$VERSION.zip"
fi
SHA256=$(shasum -a 256 "$ZIP" | cut -d ' ' -f 1)
echo "ViKey-$VERSION.zip sha256 $SHA256"

gh repo clone "$TAP" "$WORK/tap" -- --depth 1 --quiet
mkdir -p "$WORK/tap/Casks"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@SHA256@/$SHA256/g" \
	"$ROOT/packaging/vikey.rb.template" >"$WORK/tap/Casks/vikey.rb"

cd "$WORK/tap"
git add Casks/vikey.rb
if git diff --cached --quiet; then
	echo "Casks/vikey.rb is already at $VERSION. Nothing to do."
	exit 0
fi
git commit --quiet -m "Update vikey to $VERSION"
# gh gives git the credentials for an HTTPS remote. An SSH remote ignores this.
git -c credential.helper= -c 'credential.helper=!gh auth git-credential' push --quiet
echo "Pushed vikey $VERSION to $TAP."
