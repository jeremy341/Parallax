#!/bin/sh
# Run as root inside the Parallax Nest container.
set -eu

if [ "$(id -u)" -ne 0 ]; then
    echo "Run this on the Nest container as root." >&2
    exit 1
fi
if ! command -v psql >/dev/null || ! systemctl is-active --quiet postgresql; then
    echo "PostgreSQL must be running before setting up Parallax." >&2
    exit 1
fi
if [ -n "$(ss -H -ltn 'sport = :18787')" ] && ! systemctl is-active --quiet parallax.service; then
    echo "Port 18787 is already taken." >&2
    exit 1
fi

if ! id parallax >/dev/null 2>&1; then
    useradd --system --home-dir /srv/parallax --shell /usr/sbin/nologin parallax
fi
install -d -o root -g root -m 755 /srv/parallax /srv/parallax/downloads
install -d -o root -g root -m 700 /etc/parallax

if [ "$(runuser -u postgres -- psql -XAtc "SELECT 1 FROM pg_roles WHERE rolname = 'parallax'")" != "1" ]; then
    runuser -u postgres -- createuser --no-superuser --no-createdb --no-createrole parallax
fi
database_owner="$(runuser -u postgres -- psql -XAtc "SELECT pg_get_userbyid(datdba) FROM pg_database WHERE datname = 'parallax'")"
case "$database_owner" in
    '') runuser -u postgres -- createdb --owner parallax parallax ;;
    parallax) ;;
    *) echo "The existing parallax database has a different owner." >&2; exit 1 ;;
esac
runuser -u parallax -- psql -XAt --no-password -d parallax -c 'SELECT 1' >/dev/null

if [ ! -e /etc/parallax/server.env ]; then
    (umask 077; cat > /etc/parallax/server.env <<'ENV'
PUBLIC_URL=https://parallax.dino.icu
BIND=0.0.0.0:18787
DATABASE_URL=postgres://parallax@localhost/parallax?host=/var/run/postgresql&sslmode=disable
PARALLAX_AUTH=hca
HCA_CLIENT_ID=
HCA_CLIENT_SECRET=
PARALLAX_DOWNLOADS=/srv/parallax/downloads
# The address the Nest proxy connects from. Unset, every visitor shares one rate limit bucket. See README.md.
# PARALLAX_TRUSTED_PROXY=
ENV
    )
fi

# Never guessed: trusting the wrong address would let anyone claim any client address.
if ! grep -q '^PARALLAX_TRUSTED_PROXY=.' /etc/parallax/server.env; then
    if [ -n "${PARALLAX_TRUSTED_PROXY:-}" ]; then
        printf '\nPARALLAX_TRUSTED_PROXY=%s\n' "$PARALLAX_TRUSTED_PROXY" >> /etc/parallax/server.env
        echo "PARALLAX_TRUSTED_PROXY added to /etc/parallax/server.env; restart parallax.service if it is running."
    else
        echo "Warning: PARALLAX_TRUSTED_PROXY is not set in /etc/parallax/server.env, so all visitors share one rate limit bucket." >&2
        echo "Find the proxy's address as deploy/nest/README.md describes, then run this again with it set." >&2
    fi
fi

if [ ! -e /etc/systemd/system/parallax.service ]; then
    cat > /etc/systemd/system/parallax.service <<'SERVICE'
[Unit]
Description=Parallax tracker server
After=network-online.target postgresql.service
Wants=network-online.target

[Service]
Type=simple
User=parallax
Group=parallax
WorkingDirectory=/srv/parallax
EnvironmentFile=/etc/parallax/server.env
ExecStartPre=/usr/bin/test -n ${HCA_CLIENT_ID}
ExecStartPre=/usr/bin/test -n ${HCA_CLIENT_SECRET}
ExecStart=/srv/parallax/parallax-server
Restart=on-failure
RestartSec=5s
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true

[Install]
WantedBy=multi-user.target
SERVICE
fi
systemctl daemon-reload
echo "Parallax database, environment and dormant systemd service are set up."
