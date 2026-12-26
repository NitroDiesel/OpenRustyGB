#!/bin/sh
# Opens the desktop window. Running openrustygb by itself runs the read-only probe.
dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd) || exit 1
exec "$dir/openrustygb" --gui
