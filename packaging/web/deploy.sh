#!/usr/bin/env bash
# Put the web build on your own server and (re)start it there.
# The server's address goes in packaging/web/local.env (not in git):
#   TSTRIO_WEB_HOST=my-server
#   TSTRIO_WEB_URL=https://my-game.example   (optional: where Install sends http visitors)
#   TSTRIO_WEB_SAVES=1   (optional: keep a copy of each device's progress on the server, so a
#                         deleted app can get it back. No passwords: home networks only)
# Runs as a user service (no sudo); linger keeps it up after logout.
set -euo pipefail
cd "$(dirname "$0")/../.."
[ -f packaging/web/local.env ] && . packaging/web/local.env
HOST=${TSTRIO_WEB_HOST:?set it in packaging/web/local.env}
PORT=${TSTRIO_WEB_PORT:-8770}
SAVES=${TSTRIO_WEB_SAVES:+--saves}
[ -f target/web/tstrio.wasm ] || packaging/web/build.sh
ssh "$HOST" 'mkdir -p ~/tstrio-web/site ~/.config/systemd/user'
rsync -a --delete target/web/ "$HOST:tstrio-web/site/"
[ -z "${TSTRIO_WEB_URL:-}" ] || ssh "$HOST" "cat > ~/tstrio-web/site/secure.json" <<<"{\"url\":\"$TSTRIO_WEB_URL\"}"
scp -q packaging/web/serve.py "$HOST:tstrio-web/serve.py"
ssh "$HOST" "cat > ~/.config/systemd/user/tstrio-web.service <<UNIT
[Unit]
Description=T&S Solitaire Trio web version
[Service]
ExecStart=/usr/bin/python3 %h/tstrio-web/serve.py $PORT $SAVES
Restart=always
[Install]
WantedBy=default.target
UNIT
systemctl --user daemon-reload && systemctl --user enable --now tstrio-web && systemctl --user restart tstrio-web"
sleep 1
curl -fsS -o /dev/null -w "http://$HOST:$PORT/ answered %{http_code}\n" "http://$HOST:$PORT/"
