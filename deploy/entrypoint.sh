#!/bin/sh
set -eu
# Production image. Local mock auth runs from source.
if [ "${PARALLAX_AUTH:-hca}" != hca ] || [ "${PARALLAX_ALLOW_MOCK_AUTH:-0}" != 0 ]; then
  echo 'Production image requires HCA authentication; use the local setup for mock sign-in.' >&2
  exit 64
fi
case "${PUBLIC_URL:-}" in
  https://*) ;;
  *) echo 'PUBLIC_URL must be an HTTPS origin in the production image.' >&2; exit 64 ;;
esac
: "${DATABASE_URL:?DATABASE_URL is required}"
: "${HCA_CLIENT_ID:?HCA_CLIENT_ID is required}"
: "${HCA_CLIENT_SECRET:?HCA_CLIENT_SECRET is required}"
export PARALLAX_AUTH=hca
exec parallax-server "$@"
