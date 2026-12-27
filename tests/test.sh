#!/bin/sh
# Tries Python in cells of its own, in an empty folder.
# usage: tests/test.sh CELLSH PYTHON.WASM
set -eu
[ $# -eq 2 ] || { sed -n 's/^# usage/usage/p' "$0" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)

folder=$(mktemp -d)
mkdir -m 700 "$folder/run"
mkdir "$folder/programs"
cp "$1" "$folder/cellsh"
cp "$(dirname "$1")"/programs/*.wasm "$folder/programs"
cp "$2" "$folder/programs"
cp "$here/../package/python3.sh" "$folder/programs"
export XDG_DATA_HOME="$folder/data" XDG_CONFIG_HOME="$folder/config" XDG_RUNTIME_DIR="$folder/run"
cellsh() { "$folder/cellsh" "$@"; }
end() {
    for cell in work pump; do cellsh stop $cell > "$folder/log" 2>&1 || true; done
    cellsh network stop > "$folder/log" 2>&1 || true
    rm -rf "$folder"
}
trap end EXIT

# gives WANTED COMMAND: the command writes that in the cell.
gives() {
    said=$(cellsh work -c "$2" 2>&1 < /dev/null) || true
    [ "$said" = "$1" ] || { printf 'failed: %s\nIt should say: %s\nIt said: %s\n' "$2" "$1" "$said"; exit 1; }
    echo "ok  $2"
}

cellsh new work > "$folder/log"
cellsh work -c "cat > /library.py; python /library.py" < "$here/library.py"

gives "7" "echo 'print(3 + 4)' | python"
gives "['/a', 'b c'] __main__" \
    "printf '%s\n' '#!/usr/bin/env python3' 'import sys' 'print(sys.argv, __name__)' > /a; /a 'b c'"
gives "3" "python -c 'import sys; sys.exit(3)'; echo \$?"
gives "3" "echo 'import sys; sys.exit(3)' | python; echo \$?"

# Two cells, where Python is on both sides.
cd "$folder"
mkdir two
cat > two/cells.yaml <<'YAML'
network: two
cells:
  asker:
    rules: [python.rules]
  pump:
    files: {pump.py: /pump.py, pump.service: /etc/systemd/system/pump.service}
    rules: [python.rules]
    services: [pump]
YAML
mkdir two/asker two/pump
cat > two/asker/python.rules <<'RULES'
allow PUT cell://pump/power
  body
    percent number 0 to 60
  reply anything
allow GET cell://pump/power
  reply
    percent number
RULES
cat > two/pump/python.rules <<'RULES'
accept PUT asker /power
  body
    percent number 0 to 60
  reply anything
accept GET asker /power
  reply
    percent number
RULES
cat > two/pump/pump.service <<'SERVICE'
[Service]
ExecStart=/pump.py
[Install]
WantedBy=multi-user.target
SERVICE
cat > two/pump/pump.py <<'PYTHON'
#!/usr/bin/env python3
import cellsh

while True:
    asked = cellsh.take("power")
    percent = asked.value["percent"]
    if percent > 50:
        asked.answer({"error": "too much"}, 422)
        continue
    cellsh.set("power", {"percent": percent})
    asked.answer({"from": asked.sender})
PYTHON
cat > "$folder/ask.py" <<'PYTHON'
import time

import cellsh

put = lambda percent: cellsh.put("cell://pump/power", {"percent": percent})
for _ in range(50):
    try:
        answer = put(12.5)
        break
    except cellsh.Refused as refused:
        assert refused.status == 404 or refused.status == 503, refused
        time.sleep(0.2)
assert answer == {"from": "asker"}, answer
assert cellsh.get("cell://pump/power") == {"percent": 12.5}
assert put(38.57400000000001) == {"from": "asker"}
assert cellsh.get("cell://pump/power") == {"percent": 38.574}
put(12.5)
try:
    put(55)
except cellsh.Refused as refused:
    assert refused.status == 422, refused
else:
    raise AssertionError("55 is too much for the pump")
try:
    put(61)
except PermissionError:
    pass
else:
    raise AssertionError("no rule allows 61")
assert cellsh.get("cell://pump/power") == {"percent": 12.5}
print("both sides agree")
PYTHON
cd two
cellsh up -d --yes > "$folder/log" 2>&1 < /dev/null || { cat "$folder/log"; exit 1; }
said=$(cellsh two-asker -c "cat > /ask.py; python /ask.py" < "$folder/ask.py" 2>&1) || true
cellsh down > "$folder/log" 2>&1 < /dev/null
[ "$said" = "both sides agree" ] || { echo "failed: two cells: $said"; exit 1; }
echo "ok  two cells"
echo "Python works in cells."
