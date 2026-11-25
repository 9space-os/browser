#!/bin/bash
# SPDX-License-Identifier: MIT
# tests/x1-run.sh: an rc command on the X1 (booted by PXE) through its 9front-mcp, by the
# tree's client (sys/src/build/host/guest/mcp.py).  The address is the LAN's, given here, not kept
# in the repository; the token is the PXE root's (PXE_DIR/mcptoken), read, never shown.
# Logs go to /tests/browser/out/ on the X1 (the host reads them in the root:
# tests/x1-stage.sh's directory).
# usage: tests/x1-run.sh -H ADDR 'rc command' [TIMEOUT_S]
#        tests/x1-run.sh -H ADDR -w [SECONDS]       until the server answers
set -e
TOP=$(cd -P "$(dirname "$0")/.." && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# TREE, CLI_DIR (paths.env)
[ "$1" = -H ] && [ -n "$2" ] || { echo "usage: tests/x1-run.sh -H ADDR 'rc command' [TIMEOUT_S] | -w [SECONDS]" >&2; exit 2; }
addr=$2; shift 2
pxe=${PXE_DIR:-$CLI_DIR/pxe}
[ -s "$pxe/mcptoken" ] || { echo "x1-run: no $pxe/mcptoken (tree/sys/src/build/host/hw/pxe.sh)" >&2; exit 1; }
export MCPURL=http://$addr:8090/mcp
MCPTOKEN=$(tr -d ' \n' < "$pxe/mcptoken")
export MCPTOKEN
if [ "$1" = -w ]; then
	exec python3 -I "$TREE/sys/src/build/host/guest/mcp.py" wait "${2:-60}"
fi
exec python3 -I "$TREE/sys/src/build/host/guest/mcp.py" rc "$1" ${2:+"$2"}
