#!/usr/bin/env bash
# Put the web build on your own server and (re)start it there.
# The server's address goes in packaging/web/local.env (not in git):
#   TSTRIO_WEB_HOST=my-server
# Runs as a user service (no sudo); linger keeps it up after logout.
set -euo pipefail
cd "$(dirname "$0")/../.."
[ -f packaging/web/local.env ] && . packaging/web/local.env
HOST=${TSTRIO_WEB_HOST:?set it in packaging/web/local.env}
PORT=${TSTRIO_WEB_PORT:-8770}
[ -f target/web/tstrio.wasm ] || packaging/web/build.sh
ssh "$HOST" 'mkdir -p ~/tstrio-web/site ~/.config/systemd/user'
rsync -a --delete target/web/ "$HOST:tstrio-web/site/"
scp -q packaging/web/serve.py "$HOST:tstrio-web/serve.py"
ssh "$HOST" "cat > ~/.config/systemd/user/tstrio-web.service <<UNIT
[Unit]
Description=T&S Solitaire Trio web version
[Service]
ExecStart=/usr/bin/python3 %h/tstrio-web/serve.py $PORT
Restart=always
[Install]
WantedBy=default.target
UNIT
systemctl --user daemon-reload && systemctl --user enable --now tstrio-web && systemctl --user restart tstrio-web"
sleep 1
curl -fsS -o /dev/null -w "http://$HOST:$PORT/ answered %{http_code}\n" "http://$HOST:$PORT/"
