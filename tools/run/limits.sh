# Sourced by agent.sh: priority and the CPU share all sandboxes have together (#164).
# nproc is not used: it reports the slice's own quota from inside it.

# Every sandbox on the machine shares one slice: half the cores, a sixteenth while a game
# is on the desktop. 2026-12-10: load 98 on 32 cores, agents at nice -8, the game at -4 (#164).
slice=l2agents.slice
# One definition of "a game is on the desktop": tools/nightly/run.sh --playing (#231).
playing() { bash "$root/tools/nightly/run.sh" --playing >/dev/null 2>&1; }
quota() { if playing; then echo $(($cores * 100 / 16)); else echo $(($cores * 50)); fi; }
# The governor keeps a set quota current; playing() costs half a second (737 processes).
capped() { local v; v=$(systemctl --user show "$slice" -p CPUQuotaPerSecUSec --value 2>/dev/null) && [ -n "$v" ] && [ "$v" != infinity ]; }
cap() { systemctl --user set-property --runtime "$slice" "CPUQuota=$1%" CPUWeight=10 IOWeight=10; }
cmd_govern() {
  exec 8>"$base/governor.lock"; flock -n 8 || exit 0
  local q last= idle=0
  while [ "$idle" -lt 3 ]; do
    q=$(quota)
    if [ "$q" != "$last" ] && cap "$q"; then last=$q; fi
    sleep 5
    if grep -qz '^L2_SANDBOX=' /proc/[0-9]*/environ 2>/dev/null; then idle=0; else idle=$((idle + 1)); fi
  done
}
# The script joins the slice itself, so what it starts is inside without a re-exec:
# systemd-run expands $ in the command it is given.
limit() {
  local i
  [ -z "${L2_NO_LIMIT:-}" ] || return 0  # slot.test.js: a test joins no cgroup (#412)
  renice -n 19 -p $$ >/dev/null 2>&1 || true
  ionice -c 3 -p $$ 2>/dev/null || true
  env -u L2_SANDBOX setsid bash "$root/tools/run/agent.sh" _govern 9>&- </dev/null >/dev/null 2>&1 &
  if grep -q "/$slice/" /proc/self/cgroup; then return 0; fi
  if { capped || cap "$(quota)" 2>/dev/null; } && busctl --user call org.freedesktop.systemd1 /org/freedesktop/systemd1 \
    org.freedesktop.systemd1.Manager StartTransientUnit 'ssa(sv)a(sa(sv))' \
    "l2agent-$$-$RANDOM.scope" fail 2 PIDs au 1 $$ Slice s "$slice" 0 >/dev/null 2>&1; then
    for i in $(seq 100); do ! grep -q "/$slice/" /proc/self/cgroup || return 0; sleep 0.02; done
    echo "agent.sh: did not reach $slice in two seconds; running at nice 19 with no shared cap" >&2
  else
    echo "agent.sh: no systemd user slice here; running at nice 19 with no shared cap" >&2
  fi
}
