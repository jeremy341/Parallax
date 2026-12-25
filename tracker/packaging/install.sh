#!/bin/sh
# Installs Parallax for the current user: curl -fsSL https://parallax.example/install.sh | sh
set -eu

server="${PARALLAX_SERVER:-https://parallax.example}"
server="${server%/}"
release_pubkey="__PARALLAX_RELEASE_PUBKEY__"
release_p256_pubkey="__PARALLAX_RELEASE_P256_PUBKEY__"

fail() {
    echo "Sorry, $1" >&2
    exit 1
}

validate_server() {
    case "$server" in
        https://*) authority=${server#https://} ;;
        http://*)
            authority=${server#http://}
            case "$authority" in
                localhost|localhost:*|127.0.0.1|127.0.0.1:*|\[::1\]|\[::1\]:*) ;;
                *) fail "PARALLAX_SERVER must use HTTPS (HTTP is allowed only for loopback tests)." ;;
            esac
            ;;
        *) fail "PARALLAX_SERVER must be an HTTPS URL." ;;
    esac
    case "$authority" in
        ''|*/*|*\?*|*\#*|*@*|*' '*|*'	'*) fail "PARALLAX_SERVER must be an origin URL without credentials, path, query, or fragment." ;;
        *parallax.example*|*.example|example.com|*.example.com)
            fail "PARALLAX_SERVER is still an example placeholder. Set it to the server that receives Parallax data." ;;
    esac
    printf '%s\n' "$authority" | awk '
        function valid_port(p) { return p ~ /^[0-9]+$/ && p > 0 && p <= 65535 }
        {
            if ($0 ~ /^\[[0-9A-Fa-f:]+\](:[0-9]+)?$/) {
                host = $0; sub(/^\[/, "", host); sub(/\].*$/, "", host)
                if (host !~ /:/) exit 1
                if ($0 ~ /:/) { port = $0; sub(/^.*\]:/, "", port); if (port != $0 && !valid_port(port)) exit 1 }
                exit 0
            }
            count = split($0, part, ":")
            if (count > 2) exit 1
            host = part[1]
            if (host !~ /^[A-Za-z0-9.-]+$/ || host ~ /^\./ || host ~ /\.$/ || host ~ /\.\./ || host ~ /(^|\.)-/ || host ~ /-(\.|$)/) exit 1
            if (count == 2 && !valid_port(part[2])) exit 1
        }
    ' || fail "PARALLAX_SERVER is not a valid origin URL."
}

case "$(uname -s)-$(uname -m)" in
    Linux-x86_64 | Linux-amd64) target=linux-x86_64 ;;
    Linux-aarch64 | Linux-arm64) target=linux-aarch64 ;;
    Darwin-arm64 | Darwin-aarch64) target=macos-aarch64 ;;
    Darwin-x86_64)
        target=macos-x86_64
        if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
            target=macos-aarch64
        fi
        ;;
    *) fail "Parallax does not have a download for $(uname -s) on $(uname -m) yet." ;;
esac

# The released programs do not start on an older macOS, so say so before downloading them.
case "$target" in
    macos-*)
        os_version="$(sw_vers -productVersion 2>/dev/null || true)"
        case "${os_version%%.*}" in
            '' | *[!0-9]*) ;;
            *) [ "${os_version%%.*}" -ge 12 ] || fail "Parallax needs macOS 12 (Monterey) or later, and this Mac has macOS $os_version." ;;
        esac
        ;;
esac

validate_server

if command -v curl >/dev/null 2>&1; then
    fetch() { curl -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
    fetch() { wget -qO "$2" "$1"; }
else
    fail "this needs curl or wget to download Parallax, and neither is installed."
fi

if command -v sha256sum >/dev/null 2>&1; then
    sha256() { sha256sum "$1" | cut -d ' ' -f 1; }
elif command -v shasum >/dev/null 2>&1; then
    sha256() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
else
    fail "this needs sha256sum or shasum to check the download, and neither is installed."
fi

# Parses the pretty JSON (one key per line) parallax-release writes. Prints the version, or "<sha256> <size>".
manifest() {
    awk -v t="$2" -v f="$3" '
        { line = $0; gsub(/^[ \t]+|[ \t,]+$/, "", line) }
        line ~ /^"[^"]*": *\{$/ { k = line; sub(/^"/, "", k); sub(/": *\{$/, "", k); path[++d] = k; next }
        line ~ /^\}/ { d--; next }
        d == 0 && t == "" && line ~ /^"version":/ { v = line; sub(/^"version": *"/, "", v); sub(/"$/, "", v); print v; exit }
        d == 4 && path[1] == "targets" && path[2] == t && path[3] == "files" && path[4] == f {
            if (line ~ /^"sha256":/) { h = line; sub(/^"sha256": *"/, "", h); sub(/"$/, "", h) }
            if (line ~ /^"size":/) { s = line; sub(/^"size": */, "", s) }
        }
        END { if (h != "" && s != "") print h, s }
    ' "$1"
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM

echo "Looking up the latest Parallax..."
# A pinned key is base64 of a set length. Anything else, such as an unfilled placeholder, counts as none.
pinned() {
    case "$1" in '' | *[!A-Za-z0-9+/=]*) return 1 ;; esac
    [ "${#1}" -eq "$2" ]
}
ed25519_key=""
p256_key=""
if pinned "$release_pubkey" 44; then ed25519_key=$release_pubkey; fi
if pinned "$release_p256_pubkey" 124; then p256_key=$release_p256_pubkey; fi
[ -n "$ed25519_key$p256_key" ] || fail "this installer has no pinned release key, so it cannot verify downloads."

# Any openssl checks the P-256 signature. The Ed25519 one takes OpenSSL 3, which macOS does not ship, so look for one
# that Homebrew or MacPorts put in as well.
any_openssl=""
ed25519_openssl=""
for candidate in openssl /opt/homebrew/opt/openssl@3/bin/openssl /usr/local/opt/openssl@3/bin/openssl \
    /home/linuxbrew/.linuxbrew/opt/openssl@3/bin/openssl /opt/homebrew/bin/openssl /usr/local/bin/openssl /opt/local/bin/openssl; do
    command -v "$candidate" >/dev/null 2>&1 || continue
    [ -n "$any_openssl" ] || any_openssl=$candidate
    case "$("$candidate" pkeyutl -help 2>&1 </dev/null)" in
        *-rawin*) ed25519_openssl=$candidate; break ;;
    esac
done
[ -n "$any_openssl" ] || fail "this needs openssl to verify the release signature, and it is not installed."
if [ -z "$p256_key" ] && [ -z "$ed25519_openssl" ]; then
    fail "this needs OpenSSL 3 to verify the release signature, and this computer has an older one (on a Mac: brew install openssl@3)."
fi

fetch "$server/download/latest/manifest.json" "$tmp/manifest.json" ||
    fail "Parallax could not reach $server. Check your internet connection and try again."

# Turns a downloaded base64 signature into the bytes openssl reads.
decode_signature() {
    tr -d '\r\n \t' < "$1" > "$1.b64"
    "$any_openssl" base64 -d -A -in "$1.b64" -out "$1.bin" >/dev/null 2>&1 && [ -s "$1.bin" ] ||
        fail "the release signature from $server is not valid."
}
unsigned="the release manifest is not signed by a trusted Parallax key, so nothing was installed."

verified=""
if [ -n "$p256_key" ] &&
    fetch "$server/download/latest/manifest.json.p256.sig" "$tmp/manifest.json.p256.sig" 2>/dev/null; then
    {
        echo "-----BEGIN PUBLIC KEY-----"
        printf '%s\n' "$p256_key" | fold -w 64
        echo "-----END PUBLIC KEY-----"
    } > "$tmp/release.p256.pem"
    decode_signature "$tmp/manifest.json.p256.sig"
    "$any_openssl" dgst -sha256 -verify "$tmp/release.p256.pem" -signature "$tmp/manifest.json.p256.sig.bin" \
        "$tmp/manifest.json" >/dev/null 2>&1 || fail "$unsigned"
    verified=1
fi
if [ -z "$verified" ]; then
    [ -n "$ed25519_key" ] && [ -n "$ed25519_openssl" ] ||
        fail "there is no release signature from $server that this computer can check, so nothing was installed."
    fetch "$server/download/latest/manifest.json.sig" "$tmp/manifest.json.sig" ||
        fail "the release signature could not be downloaded from $server, so nothing was installed."
    printf '%s\n' "-----BEGIN PUBLIC KEY-----" "MCowBQYDK2VwAyEA${ed25519_key}" "-----END PUBLIC KEY-----" > "$tmp/release.pub.pem"
    decode_signature "$tmp/manifest.json.sig"
    "$ed25519_openssl" pkeyutl -verify -pubin -inkey "$tmp/release.pub.pem" -rawin -in "$tmp/manifest.json" \
        -sigfile "$tmp/manifest.json.sig.bin" >/dev/null 2>&1 || fail "$unsigned"
fi
version="$(manifest "$tmp/manifest.json" "" "")"
printf '%s\n' "$version" | awk '
    $0 ~ /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/ { valid = 1 }
    END { if (!valid) exit 1 }
' || fail "the download list from $server has an invalid version. Try again in a few minutes."

echo "Downloading Parallax $version for $target..."
for name in parallax parallaxd; do
    entry="$(manifest "$tmp/manifest.json" "$target" "$name")"
    [ -n "$entry" ] || fail "Parallax $version has no $name for $target."
    want="${entry% *}"
    size="${entry#* }"
    case "$want" in ''|*[!0-9a-f]*) fail "the download list from $server has an invalid checksum for $name." ;; esac
    [ "${#want}" -eq 64 ] || fail "the download list from $server has an invalid checksum for $name."
    case "$size" in ''|*[!0-9]*|0|0*) fail "the download list from $server has an invalid size for $name." ;; esac
    fetch "$server/download/$version/$target/$name" "$tmp/$name" || fail "$name could not be downloaded. Try again in a few minutes."
    [ "$(wc -c <"$tmp/$name" | tr -d ' ')" = "$size" ] || fail "the downloaded $name is incomplete, so nothing was installed. Try again."
    [ "$(sha256 "$tmp/$name")" = "$want" ] || fail "the downloaded $name does not match its checksum, so nothing was installed."
    chmod +x "$tmp/$name"
done

# The script itself arrives on stdin (curl ... | sh), so install answers its questions from the terminal, or skips them.
if [ -t 1 ] && (: </dev/tty) 2>/dev/null; then
    "$tmp/parallax" install --server "$server" "$@" </dev/tty
else
    "$tmp/parallax" install --server "$server" "$@" </dev/null
fi
command -v parallax >/dev/null 2>&1 || echo "Open a new terminal to use the parallax command."
