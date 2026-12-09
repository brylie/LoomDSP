#!/bin/sh
# Install Ubuntu packages in CI, bounded in time.
#
#   sh scripts/ci-apt-install.sh PACKAGE...
#
# One apt step once took 11 minutes on one runner and 10 s on the others
# (a slow mirror). So each attempt has a time limit, and a slow attempt is
# tried once more. The package files go to ~/.apt-archives, which the
# workflow caches (actions/cache, keyed on the package list), so a warm run
# downloads nothing.
#
# The first attempt installs from the image's own package lists, without
# `apt-get update`. If those lists are stale or missing, the install fails
# fast, and the next attempts update them first.
set -u

limit=180
archives="$HOME/.apt-archives"
mkdir -p "$archives/partial"
# apt downloads as root; give the folder back to the runner afterwards, so
# actions/cache can read and save it.
options="-o Dir::Cache::Archives=$archives -o Acquire::Retries=3 -o Acquire::http::Timeout=30 -o Acquire::https::Timeout=30"

install() {
    # shellcheck disable=SC2086 # the options are words on purpose
    sudo timeout "$limit" apt-get install -y $options "$@"
}

update() {
    # shellcheck disable=SC2086
    sudo timeout "$limit" apt-get update $options
}

status=1
if install "$@"; then
    status=0
else
    for attempt in 1 2; do
        echo "ci-apt-install: attempt $attempt with apt-get update (limit ${limit}s each)"
        # A time limit can stop an install mid-unpack; finish what it left,
        # or the next attempt fails on "dpkg was interrupted".
        sudo timeout "$limit" dpkg --configure -a || true
        if update && install "$@"; then
            status=0
            break
        fi
    done
fi
sudo chown -R "$(id -u):$(id -g)" "$archives"
exit "$status"
