#!/usr/bin/env bash
# #337: the nightly Windows build, run on a Windows VM of this machine: title screen,
# a new game, File, Load. `windows.sh [zip]`; with no zip it downloads the `nightly` release.
# docs/environment.md "The nightly Windows run" says what the VM needs.
#
# Needs L2WIN_DIR (logs, the download), LORDS2_DIR (the original's install, copied into the
# VM when it is not there), L2WIN_VM (the libvirt domain) and L2WIN_KEY (the ssh key its
# account `l2` accepts); windows-install.sh writes all four to the unit's environment file.
# L2WIN_REPO (default brettins/open-lords2). NIGHTLY_NO_ISSUE=1 leaves GitHub alone;
# L2WIN_NOW=1 runs it by hand while a game is on the desktop.
set -u
: "${L2WIN_DIR:?}" "${LORDS2_DIR:?}" "${L2WIN_VM:?}" "${L2WIN_KEY:?}"
VM=$L2WIN_VM
LOG=$L2WIN_DIR/windows.log
OUT=$L2WIN_DIR/last-run.txt
mkdir -p "$L2WIN_DIR"
stamp() { date '+%Y-%m-%d %H:%M'; }
line() { echo "$(stamp) $*" >> "$LOG"; }
say() { echo "$*" | tee -a "$OUT"; }
v() { virsh -c qemu:///system "$@"; }

here=$(cd "$(dirname "$0")" && pwd)
if [ -z "${L2WIN_NOW:-}" ] && who=$(bash "$here/run.sh" --playing); then line "not started: a game is running ($who)"; exit 0; fi

# A second run would delete this one's download and remake the disk under it.
exec 9> "$L2WIN_DIR/lock"
flock -n 9 || { line "not started: another run holds the lock"; exit 0; }
ZIP=${1:-}
if [ -z "$ZIP" ]; then
  rm -rf "$L2WIN_DIR/zip"; mkdir -p "$L2WIN_DIR/zip"
  gh release download nightly --repo "${L2WIN_REPO:-brettins/open-lords2}" --pattern '*.zip' --dir "$L2WIN_DIR/zip" \
    || { line "not run: no nightly zip"; exit 0; }
  ZIP=$(ls "$L2WIN_DIR"/zip/*.zip | head -1)
fi
BUILD=$(basename "$ZIP" .zip)

rm -rf "$L2WIN_DIR/shots" "$L2WIN_DIR"/ssh-*; mkdir -p "$L2WIN_DIR/shots"
: > "$OUT"
[ "$(v domstate "$VM" 2>/dev/null)" = "shut off" ] || v destroy "$VM" >/dev/null 2>&1
DISK=$(v domblklist "$VM" --details 2>/dev/null | awk '$2=="disk"{print $4;exit}')
BASE=$(qemu-img info --output=json "$DISK" 2>/dev/null | sed -n 's/.*"backing-filename": "\(.*\)",*/\1/p' | head -1)
FMT=$(qemu-img info --output=json "$DISK" 2>/dev/null | sed -n 's/.*"backing-filename-format": "\(.*\)",*/\1/p' | head -1)
if [ -n "$BASE" ]; then
  rm -f "$DISK" && qemu-img create -q -f qcow2 -b "$BASE" -F "${FMT:-qcow2}" "$DISK" || { line "not run: the VM's disk was not made again"; exit 0; }
fi
v start "$VM" >/dev/null || { line "not run: the VM $VM did not start"; exit 0; }
off() {
  if [ -z "$BASE" ]; then
    v shutdown "$VM" >/dev/null 2>&1
    for _ in $(seq 30); do [ "$(v domstate "$VM" 2>/dev/null)" = running ] || return 0; sleep 2; done
  fi
  v destroy "$VM" >/dev/null 2>&1
}
trap off EXIT
START=$(date +%s)
trap 'line "$BUILD stopped after $(( $(date +%s) - START ))s: terminated"; exit 0' TERM

IP=
for _ in $(seq 120); do
  IP=$(v domifaddr "$VM" 2>/dev/null | awk '/ipv4/{sub("/.*","",$4);print $4;exit}')
  [ -n "$IP" ] && timeout 3 bash -c "</dev/tcp/$IP/22" 2>/dev/null && break
  IP=; sleep 5
done
[ -n "$IP" ] || { line "not run: the VM $VM never answered ssh"; exit 0; }
SSH=(-i "$L2WIN_KEY" -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o UserKnownHostsFile="$L2WIN_DIR/known_hosts"
  -o ConnectTimeout=10 -o ServerAliveInterval=5 -o ServerAliveCountMax=3
  -o ControlMaster=auto -o ControlPath="$L2WIN_DIR/ssh-%C" -o ControlPersist=120 -o LogLevel=ERROR)
# [I] ControlPersist=120 leaves the ssh master running 120 s; it inherits the lock's descriptor 9, which 9>&- closes.
win() { ssh "${SSH[@]}" "l2@$IP" "$@" 9>&-; }
put() { scp -q -r "${SSH[@]}" "$@" 9>&-; }

win 'if not exist C:\l2 mkdir C:\l2' || { line "not run: ssh to $IP failed"; exit 0; }
# [I] ssh answers before `l2` is signed in, and a task started then runs nothing; one run failed without this wait, four passed with it.
for _ in $(seq 60); do win 'tasklist /fi "imagename eq explorer.exe" /nh' | grep -qi explorer && break; sleep 2; done
win 'tasklist /fi "imagename eq explorer.exe" /nh' | grep -qi explorer || { line "not run: no desktop (explorer.exe) on the VM after 120 s"; exit 0; }
if ! win 'if exist C:\l2\game\L2_maps.dat (exit 0) else (exit 1)'; then
  win 'rmdir /s /q C:\l2\game.new 2>nul & exit 0'
  put "$LORDS2_DIR" "l2@$IP:C:/l2/game.new" && win 'move C:\l2\game.new C:\l2\game >nul' \
    || { line "not run: the game's files did not copy"; exit 0; }
fi
win 'taskkill /f /im l2-game.exe >nul 2>&1 & del C:\l2\exit.txt C:\l2\game.log C:\l2\run.cmd 2>nul & rmdir /s /q C:\l2\build C:\l2\remote C:\l2\data 2>nul & mkdir C:\l2\build C:\l2\remote C:\l2\data 2>nul & exit 0'
# Wide=0: a 640 frame, the one the clicks below are for. Magic is `prefs::MAGIC` 0x7EC, without
# which `prefs::decode` discards the file; it keeps the default of every key not named.
win '(echo [Options]& echo Magic=2028& echo Wide=0)> C:\l2\data\prefs.ini' \
  && put "$ZIP" "l2@$IP:C:/l2/build.zip" && win 'tar -xf C:\l2\build.zip -C C:\l2\build' \
  && put "$here/windows-run.cmd" "l2@$IP:C:/l2/run.cmd" \
  || { line "not run: the build did not copy or unpack"; exit 0; }

# [V] a first sign-in leaves the Start menu open, and the game under it drew no frame; Escape closes it.
v send-key "$VM" KEY_ESC >/dev/null 2>&1
win 'schtasks /create /f /tn l2run /sc once /st 23:59 /it /ru l2 /tr C:\l2\run.cmd >nul && schtasks /run /tn l2run >nul' \
  || { line "not run: the game's task did not start"; exit 0; }

status() { win 'type C:\l2\remote\status 2>nul' | head -1 | tr -d '\r'; }
alive() { win 'tasklist /fi "imagename eq l2-game.exe" /nh' | grep -qi l2-game; }
send() { win "echo $*>> C:\\l2\\remote\\in"; }
waitfor() { for _ in $(seq 60); do status | grep -q "$1" && return 0; alive || return 1; sleep 1; done; return 1; }
shot() { send "shot $1"; sleep 2; put "l2@$IP:C:/l2/remote/$1.ppm" "$L2WIN_DIR/shots/" 2>/dev/null; }

report() {
  [ -z "${NIGHTLY_NO_ISSUE:-}" ] || return 0
  local body=$L2WIN_DIR/issue.md
  if [ "$1" = green ]; then
    echo "Passed again on \`$BUILD\`." > "$body"
  else
    {
      echo "The nightly run of the Windows build on a Windows VM failed on \`$BUILD\` ($(stamp))."
      echo
      echo '```'
      cat "$OUT"
      echo '```'
      echo
      echo "Written by \`tools/nightly/windows.sh\`, which closes this issue on the next night that passes."
    } > "$body"
  fi
  GH_REPO=${L2WIN_REPO:-brettins/open-lords2} bash "$here/issue.sh" 'Nightly Windows run' "$1" "$body" \
    || line "$BUILD: the issue was not written"
}

STEP=
fail() {
  say "FAILED at: $STEP"
  say "$(status)"
  alive && say "the process is alive" || say "the process is gone"
  win 'type C:\l2\game.log 2>nul' | tr -d '\r' | tail -20 | tee -a "$OUT"
  # 0xC0000135 is -1073741515, a DLL not found (#338); 0xC00000FD is -1073741571, a stack overflow (#335).
  code=$(win 'type C:\l2\exit.txt 2>nul' | tr -d '\r ')
  say "exit code: ${code:-none}"
  alive && shot failed
  line "$BUILD RED at: $STEP"
  report red
  exit 1
}
step() { STEP=$1; say "step: $STEP"; }

step "the build starts"
for _ in $(seq 60); do [ -n "$(status)" ] && break; sleep 1; done
[ -n "$(status)" ] || fail

step "the title screen"
for _ in $(seq 8); do status | grep -q Movie && send "key escape"; sleep 1.5; done
waitfor 'Setup(Title)' || fail
shot title

step "a new game starts from the menus"
sleep 1; send "click 319 102"; waitfor 'Setup(Options)' || fail
sleep 1; send "click 319 102"; waitfor 'Setup(Campaign)' || fail
sleep 1; send "click 192 129"; waitfor 'Setup(Shield)' || fail
sleep 4; send "click 431 226"
waitfor 'Campaign' || fail
for i in 1 2 3 4 5 6; do
  status | grep -qE 'Message|Tip' || break
  y=235; [ $((i % 2)) = 1 ] || y=332
  send "click 426 $y"; sleep 1.5
done
alive || fail
shot newgame

step "a saved game loads through File, Load"
send "click 20 12"; sleep 1; send "click 48 64"; sleep 2
status | grep -q 'SaveLoad(Load)' || fail
send "click 335 222"; sleep 6
alive || fail
status | grep -q 'Campaign' || fail
status | grep -q 'SaveLoad' && fail
shot loaded

step "the process is still alive after the load"
sleep 3; alive || fail
send close; sleep 2
say "passed: $BUILD"
line "$BUILD green"
report green
exit 0
