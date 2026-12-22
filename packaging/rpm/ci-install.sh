#!/usr/bin/env bash
# CI: install the .rpm on a clean Fedora. Fedora's mirrors sometimes crawl, so the
# downloads get three tries with a time limit (each try can land on another mirror).
# If they never finish, the test is skipped with a warning and the other installers
# aren't held up. A package that really can't be installed still fails.
set -uo pipefail
rpm --import packaging/rpm/RPM-GPG-KEY-tstrio
if rpm -qpi pkg/*.rpm | grep -q '^Signature *:.*Key ID'; then rpm -K pkg/*.rpm || exit 1; else echo "package is not signed"; fi
WANT=(./pkg/*.rpm xorg-x11-server-Xvfb mesa-dri-drivers)
for try in 1 2 3; do
  timeout -k 10 "${TRY_SECONDS:-180}" dnf install -y --downloadonly "${WANT[@]}"
  code=$?
  if [ $code = 0 ]; then
    exec dnf install -y "${WANT[@]}"
  fi
  echo "try $try: downloads ended with code $code"
done
# 124 and 137: out of time. Anything else is a real failure.
case $code in 124|137) ;; *) exit $code ;; esac
echo "::warning::Fedora's download server was too slow, so the Fedora install test was skipped"
echo "SKIP_PLAY=1" >> "${GITHUB_ENV:-/dev/null}"
