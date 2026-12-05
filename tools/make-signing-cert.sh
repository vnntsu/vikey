#!/bin/sh
# Creates a self-signed code-signing identity "ViKey Local Signing" in the
# login keychain. Run it once per machine.
#
# Why: macOS keys the Accessibility (TCC) grant to the designated requirement
# of the app. An ad hoc signature pins the cdhash, so each rebuild loses the
# grant. A stable certificate pins the certificate instead, so the grant
# survives rebuilds.
#
# The script is idempotent. It does nothing if the identity exists.
set -eu

NAME="ViKey Local Signing"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"
# Use the system LibreSSL. Its PKCS#12 output uses algorithms that
# `security import` accepts. OpenSSL 3 needs -legacy for the same result.
OPENSSL=/usr/bin/openssl

if security find-identity -p codesigning "$KEYCHAIN" | grep -q "\"$NAME\""; then
	echo "Identity \"$NAME\" exists. Nothing to do."
	exit 0
fi
if security find-certificate -c "$NAME" "$KEYCHAIN" >/dev/null 2>&1; then
	echo "Certificate \"$NAME\" exists without its private key." >&2
	echo "Delete it in Keychain Access, then run this script again." >&2
	exit 1
fi

# The private key stays in this directory. The trap deletes it on exit.
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT INT TERM
umask 077

cat >"$TMP/cert.cnf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
subjectKeyIdentifier = hash
EOF

"$OPENSSL" req -x509 -newkey rsa:2048 -nodes -sha256 -days 3650 \
	-config "$TMP/cert.cnf" -keyout "$TMP/key.pem" -out "$TMP/cert.pem" 2>/dev/null

# The p12 password protects the file only while it exists in $TMP.
PASS=$(LC_ALL=C tr -dc 'A-Za-z0-9' </dev/urandom | head -c 32)
"$OPENSSL" pkcs12 -export -name "$NAME" \
	-inkey "$TMP/key.pem" -in "$TMP/cert.pem" \
	-out "$TMP/identity.p12" -passout "pass:$PASS"

# -T lets codesign use the key without a keychain prompt.
security import "$TMP/identity.p12" -k "$KEYCHAIN" -f pkcs12 \
	-P "$PASS" -T /usr/bin/codesign

echo "Created \"$NAME\". Build with: make app"
