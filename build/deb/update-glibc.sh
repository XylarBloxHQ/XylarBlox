#!/bin/sh
set -eu

minimum="$1"
too_old_system=3
export DEBIAN_FRONTEND=noninteractive LC_ALL=C

apt-get update
candidate=$(apt-cache policy libc6 | sed -n 's/^  Candidate: //p')
if ! dpkg --compare-versions "${candidate:-0}" ge "$minimum"; then
    exit "$too_old_system"
fi
apt-get install --yes --fix-broken --no-remove
apt-get install --yes --only-upgrade --no-remove libc6 libc-bin
