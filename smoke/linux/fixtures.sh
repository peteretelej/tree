#!/bin/bash
set -euo pipefail
umask 022
export PATH=/usr/bin:/bin LC_ALL=C
cd /fixtures

mkdir project root pipes class sockets links modes times grouped dates blocked ignore 'my project'
mkdir project/src modes/docs grouped/adir grouped/zdir 'my project/sub dir'
touch project/src/main.rs root/keep.rs root/drop.txt
ln -s ../project/src root/link
touch 'class/]tag' 'class/|tag' class/a.rs class/skip.txt
mkfifo pipes/pipe
touch pipes/regular
python3 -IB - <<'PY'
import socket

with socket.socket(socket.AF_UNIX) as endpoint:
    endpoint.bind("sockets/service")
PY

ln -s ../project/src links/dir-link
ln -s ../project/src/main.rs links/file-link
ln -s ../missing links/dangling
touch modes/docs/readme modes/plain modes/run
chmod 0755 modes/run
chmod 0640 modes/docs/readme
chmod 0444 modes/plain
touch 'my project/sub dir/file name.txt' 'my project/z.txt'

touch -d @0 times/z-old grouped/z-old dates/epoch
touch -d @951782400 times/b-tie times/c-tie dates/leap
touch -d @1700000000 times/a-new grouped/a-new dates/current
touch -d @1700000000 grouped/adir
touch -d @951782400 grouped/zdir
touch -d @-0.001 dates/before
touch -d @4107542400 dates/future

printf '%s\n' 'x\ ' 'y ' >ignore/.gitignore
touch ignore/x 'ignore/x ' ignore/y 'ignore/y '
printf '%s\n' 'src/main.rs' >private.txt
touch blocked/hidden
chmod 0000 blocked private.txt
