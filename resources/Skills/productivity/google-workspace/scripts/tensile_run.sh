#!/bin/sh
# Run a google-workspace script under the Tensile runtime interpreter.
# The Google client libraries live in Tensile' PM-managed extra, which is only
# importable after `import tensile_bootstrap`; a bare python3 (even with
# PYTHONPATH pointed at tensile) cannot import google_auth_oauthlib.
# Usage: sh tensile_run.sh /path/to/script.py [args...]
set -e
[ $# -ge 1 ] || { echo "usage: tensile_run.sh SCRIPT.py [args...]" >&2; exit 2; }
CMD=$(tensile --print-runtime-command 2>/dev/null) || {
  echo "ERROR: 'tensile --print-runtime-command' failed (is tensile on PATH?)" >&2; exit 1; }
# Output is a JSON argv: ["/path/to/python3", "-I", "-c", "... sys.path.insert(0, '/path/to/tensile') ..."]
PY=$(printf '%s\n' "$CMD" | sed -nE 's/^\["([^"]+)".*/\1/p')
ROOT=$(printf '%s\n' "$CMD" | sed -nE "s/.*sys\.path\.insert\(0, '([^']+)'\).*/\1/p")
if [ ! -x "$PY" ] || [ ! -d "$ROOT" ]; then
  echo "ERROR: could not parse Tensile runtime (PY=$PY ROOT=$ROOT)" >&2; exit 1
fi
SCRIPT=$1; shift
exec "$PY" -I -c "
import os, sys, runpy
for k in ('PYTHONHOME', 'PYTHONPATH', 'VIRTUAL_ENV'):
    os.environ.pop(k, None)
root, script = sys.argv[1], os.path.abspath(sys.argv[2])
sys.path.insert(0, root)
sys._tensile_pin_default_home = True
import tensile_bootstrap
if not os.environ.get('TENSILE_HOME'):
    from tensile_constants import get_default_tensile_root
    os.environ['TENSILE_HOME'] = str(get_default_tensile_root())
sys.path.insert(0, os.path.dirname(script))
sys.argv = [script] + sys.argv[3:]
runpy.run_path(script, run_name='__main__')
" "$ROOT" "$SCRIPT" "$@"
