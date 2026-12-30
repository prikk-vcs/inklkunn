#!/usr/bin/env bash
# The operations rehearsal (RFC 012 D-4; 0.6.0's N-12): the backup and the restore with REAL pipes and a REAL kill.
#
# What it does, in order (each step stops the script, loudly, when it does not hold):
#   1. makes a wiki with one page, in a source volume;
#   2. starts `serve` on it and checks that it is healthy;
#   3. runs  `backup --to - | age -r KEY | age -d -i KEY | restore --from -`  into a FRESH volume (the encrypted archive is kept, as
#      an operator keeps it), and checks that the backup id the backup said is the one the restore says back;
#   4. runs a second `restore` into another fresh volume and KILLS it with SIGKILL while it is reading the archive (the archive's
#      first half goes in through a pipe, which then stalls, so the kill lands mid-way and not by luck of timing); checks that
#      `.restoring/` is left, that `serve` refuses to start over it, and that the restore, run again, succeeds;
#   5. starts `serve` on each restored volume;
#   6. checks that `/-/health` answers `ok` and that the page is read;
#   7. (0.7.0, R6-6) a REMOVAL on the source volume: a wiki is imported from a bundle whose history names an author, `wiki remove` is
#      planned with a name no change carries (refused, no digest), then with the author's name (read from standard input), run with
#      the plan's digest, and the volume is searched for the name (found before, nowhere after); `compact` runs, `status` verifies,
#      `serve` is started on the rebuilt wiki, which answers, and its history page does not say the name. In the image this is the
#      confined run of the real build: the seed directory is a tmpfs a new container does not have, and only here is that seen.
#
# How inklkunn is invoked (one of the two; the first that is set wins):
#   INKLKUNN_IMAGE=<image>   the container image built from the Dockerfile (prikk on PATH, user 10001, /var/lib/inklkunn a volume):
#                            the way release.yml runs it. CONTAINER_ENGINE names the engine (default `docker`).
#   INKLKUNN_BIN=<path>      a built binary on this machine (a debug build is fine), with prikk on PATH. INKLKUNN_FLAGS holds the
#                            flags put before the command, for example `--dev-unconfined` where bubblewrap is not usable.
# Needed on PATH either way: age and age-keygen (a pinned release: release.yml installs it, checked against its recorded
# checksum), curl, mkfifo, base64. In container mode every volume is a named volume, removed at the end.
# KEEP_WORK=1 keeps the working directory (logs, the encrypted archive) for a look.
set -euo pipefail

APP_HOST="wiki.example"
APP_ORIGIN="https://${APP_HOST}"
CONTENT_ORIGIN="https://files.wiki.example"
SLUG="handbook"
PAGE_TEXT="Hello rehearsal."
IN_CONTAINER="/var/lib/inklkunn"

say() { printf '== %s\n' "$*"; }
die() { printf 'rehearsal FAILED: %s\n' "$*" >&2; exit 1; }

# ---- how inklkunn is invoked ----------------------------------------------------------------------------------------------
MODE=""
if [ -n "${INKLKUNN_IMAGE:-}" ]; then
  MODE="container"
  ENGINE="${CONTAINER_ENGINE:-docker}"
  command -v "$ENGINE" > /dev/null || die "${ENGINE} is not on PATH"
elif [ -n "${INKLKUNN_BIN:-}" ]; then
  MODE="local"
  [ -x "$INKLKUNN_BIN" ] || die "INKLKUNN_BIN ${INKLKUNN_BIN} is not an executable file"
  FLAGS=()
  if [ -n "${INKLKUNN_FLAGS:-}" ]; then read -r -a FLAGS <<< "$INKLKUNN_FLAGS"; fi
else
  die "set INKLKUNN_IMAGE (a container image) or INKLKUNN_BIN (a built binary)"
fi
for tool in age age-keygen curl mkfifo base64 head tail wc grep sed tee; do
  command -v "$tool" > /dev/null || die "${tool} is not on PATH"
done

WORK="$(mktemp -d)"
LOGS="${WORK}/logs"
mkdir -p "$LOGS" "${WORK}/in/pages"
printf '# Welcome\n\n%s\n' "$PAGE_TEXT" > "${WORK}/in/pages/Home.md"
chmod -R a+rX "${WORK}/in"
RUN_ID="rehearse-ops-$$"
PORT="${INKLKUNN_REHEARSE_PORT:-$((20000 + RANDOM % 20000))}"
declare -A PIDS=()
VOLUMES=()
FEEDER=""

# ---- cleanup, and the logs of a run that failed ---------------------------------------------------------------------------
on_exit() {
  local rc=$?
  trap - EXIT
  set +e
  if [ "$rc" -ne 0 ] && [ -d "$LOGS" ]; then
    for f in "$LOGS"/*; do
      [ -f "$f" ] || continue
      printf '\n---- %s ----\n' "${f##*/}" >&2
      tail -n 40 "$f" >&2
    done
  fi
  if [ -n "$FEEDER" ]; then kill "$FEEDER" 2> /dev/null; fi
  local name
  for name in "${!PIDS[@]}"; do
    if [ "$MODE" = "container" ]; then
      "$ENGINE" rm -f "${RUN_ID}-${name}" > /dev/null 2>&1
    else
      kill -KILL "${PIDS[$name]}" 2> /dev/null
    fi
  done
  wait 2> /dev/null
  if [ "$MODE" = "container" ]; then
    local volume
    for volume in "${VOLUMES[@]}"; do "$ENGINE" volume rm -f "$volume" > /dev/null 2>&1; done
  fi
  if [ "${KEEP_WORK:-0}" = "1" ]; then
    printf 'the working directory is kept: %s\n' "$WORK" >&2
  else
    rm -rf "$WORK"
  fi
  exit "$rc"
}
trap on_exit EXIT

# ---- volumes --------------------------------------------------------------------------------------------------------------
# A volume holds `secret` (outside the data directory, by design) and, once something is restored or made, `data/`.
vol_path() { printf '%s/vol-%s' "$WORK" "$1"; }
vol_name() { printf '%s-%s' "$RUN_ID" "$1"; }

# The security options the release workflow runs the image with (SECURITY.md, "What a host needs for confinement"), and what an
# operator adds back beside them.
CONTAINER_OPTS=(
  --security-opt seccomp=unconfined --security-opt apparmor=unconfined --security-opt systempaths=unconfined
  --cap-drop ALL --security-opt no-new-privileges --read-only --tmpfs /tmp
)

# CMD becomes the command that runs inklkunn with the arguments, in volume $1, under the name $2 (container mode: the container's).
build_cmd() {
  local vol="$1" name="$2"
  shift 2
  if [ "$MODE" = "container" ]; then
    CMD=("$ENGINE" run --rm -i --name "${RUN_ID}-${name}" "${CONTAINER_OPTS[@]}"
      -v "$(vol_name "$vol"):${IN_CONTAINER}" -v "${WORK}/in:/rehearsal-in:ro"
      -e "INKLKUNN_DATA_DIR=${IN_CONTAINER}/data" -e "INKLKUNN_SECRET_FILE=${IN_CONTAINER}/secret"
      -e "INKLKUNN_APP_ORIGIN=${APP_ORIGIN}" -e "INKLKUNN_CONTENT_ORIGIN=${CONTENT_ORIGIN}" -e "INKLKUNN_BIND=0.0.0.0:8080"
      "$INKLKUNN_IMAGE" "$@")
  else
    local dir
    dir="$(vol_path "$vol")"
    # `env` execs the binary: the process the shell started is the one that is killed.
    CMD=(env "INKLKUNN_DATA_DIR=${dir}/data" "INKLKUNN_SECRET_FILE=${dir}/secret"
      "INKLKUNN_APP_ORIGIN=${APP_ORIGIN}" "INKLKUNN_CONTENT_ORIGIN=${CONTENT_ORIGIN}" "INKLKUNN_BIND=127.0.0.1:${PORT}"
      "$INKLKUNN_BIN" "${FLAGS[@]}" "$@")
  fi
}

# Make a volume that holds only the secret (the same bytes in every volume: a restore needs the secret that made the backup).
vol_make() {
  local vol="$1"
  if [ "$MODE" = "container" ]; then
    "$ENGINE" volume create "$(vol_name "$vol")" > /dev/null
    VOLUMES+=("$(vol_name "$vol")")
    "$ENGINE" run --rm -i "${CONTAINER_OPTS[@]}" -v "$(vol_name "$vol"):${IN_CONTAINER}" --entrypoint sh "$INKLKUNN_IMAGE" \
      -c "umask 077; cat > ${IN_CONTAINER}/secret" < "${WORK}/secret"
  else
    mkdir -p "$(vol_path "$vol")"
    install -m 0600 "${WORK}/secret" "$(vol_path "$vol")/secret"
  fi
}

# Is there a path (relative to the volume's root) in the volume?
vol_has() {
  local vol="$1" rel="$2"
  if [ "$MODE" = "container" ]; then
    "$ENGINE" run --rm "${CONTAINER_OPTS[@]}" -v "$(vol_name "$vol"):${IN_CONTAINER}" --entrypoint test "$INKLKUNN_IMAGE" \
      -e "${IN_CONTAINER}/${rel}"
  else
    [ -e "$(vol_path "$vol")/${rel}" ]
  fi
}

# ---- running inklkunn -----------------------------------------------------------------------------------------------------
# In the foreground: ik <volume> <arguments...>  (standard input and output are the caller's).
ik() {
  local vol="$1"
  shift
  build_cmd "$vol" "fg-$RANDOM" "$@"
  "${CMD[@]}"
}

# In the background: ik_start <volume> <name> <stdin file> <arguments...>; its output is logs/<name>.log.
ik_start() {
  local vol="$1" name="$2" stdin="$3"
  shift 3
  build_cmd "$vol" "$name" "$@"
  "${CMD[@]}" < "$stdin" > "${LOGS}/${name}.log" 2>&1 &
  PIDS[$name]=$!
}

# SIGKILL, and what the process said when it died (137).
ik_kill() {
  local name="$1" status=0
  if [ "$MODE" = "container" ]; then
    "$ENGINE" kill --signal KILL "${RUN_ID}-${name}" > /dev/null
  else
    kill -KILL "${PIDS[$name]}"
  fi
  wait "${PIDS[$name]}" 2> /dev/null || status=$?
  unset "PIDS[$name]"
  return "$status"
}

# SIGTERM: the server's request to stop; it must stop cleanly.
ik_stop() {
  local name="$1" status=0
  if [ "$MODE" = "container" ]; then
    "$ENGINE" stop --time 30 "${RUN_ID}-${name}" > /dev/null
  else
    kill -TERM "${PIDS[$name]}"
  fi
  wait "${PIDS[$name]}" || status=$?
  unset "PIDS[$name]"
  [ "$status" -eq 0 ] || die "the server ${name} did not stop cleanly (status ${status})"
}

# A GET to the running server ${1}, from where it can be reached.
http_get() {
  local name="$1" path="$2"
  if [ "$MODE" = "container" ]; then
    "$ENGINE" exec "${RUN_ID}-${name}" curl -fsS --max-time 10 -H "Host: ${APP_HOST}" "http://127.0.0.1:8080${path}"
  else
    curl -fsS --max-time 10 -H "Host: ${APP_HOST}" "http://127.0.0.1:${PORT}${path}"
  fi
}

# Start `serve` on a volume and wait until it answers.
serve_start() {
  local vol="$1" name="$2" tries=0
  ik_start "$vol" "$name" /dev/null serve
  until [ "$(http_get "$name" /-/health 2> /dev/null || true)" = "ok" ]; do
    tries=$((tries + 1))
    kill -0 "${PIDS[$name]}" 2> /dev/null || die "the server ${name} stopped while it was starting"
    [ "$tries" -lt 120 ] || die "the server ${name} did not answer /-/health within a minute"
    sleep 0.5
  done
}

# ---- 0. the invocation is what it says ------------------------------------------------------------------------------------
if [ "$MODE" = "container" ]; then
  say "the image runs as user 10001 with prikk on PATH"
  [ "$("$ENGINE" run --rm --entrypoint id "$INKLKUNN_IMAGE" -u)" = "10001" ] || die "the image's user is not 10001"
  "$ENGINE" run --rm --entrypoint prikk "$INKLKUNN_IMAGE" --version > /dev/null || die "prikk is not on the image's PATH"
fi
head -c 48 /dev/urandom | base64 -w0 > "${WORK}/secret"
chmod 600 "${WORK}/secret"
age-keygen -o "${WORK}/age.key" 2> /dev/null
RECIPIENT="$(age-keygen -y "${WORK}/age.key")"

# ---- 1. a wiki, with a page ------------------------------------------------------------------------------------------------
say "1. a wiki is made"
vol_make source
if [ "$MODE" = "container" ]; then IMPORT_DIR="/rehearsal-in"; else IMPORT_DIR="${WORK}/in"; fi
ik source wiki create "$SLUG" --name "Handbook" --visibility public > "${LOGS}/wiki-create.log" 2>&1 \
  || die "the wiki could not be made (logs/wiki-create.log)"
ik source wiki import-folder "$SLUG" "$IMPORT_DIR" > "${LOGS}/wiki-import.log" 2>&1 \
  || die "the page could not be imported (logs/wiki-import.log)"

# ---- 2. serve ---------------------------------------------------------------------------------------------------------------
say "2. serve is started on it"
serve_start source serve-source
[ "$(http_get serve-source /-/health)" = "ok" ] || die "/-/health does not answer ok"
page="$(http_get serve-source "/${SLUG}/Home")"
[[ "$page" == *"$PAGE_TEXT"* ]] || die "the page is not read from the source"

# ---- 3. the pipe -----------------------------------------------------------------------------------------------------------
say "3. backup --to - | age | age -d | restore --from -  into a fresh volume (the server keeps running)"
vol_make piped
ik source backup --to - < /dev/null 2> "${LOGS}/backup.err" \
  | age -r "$RECIPIENT" \
  | tee "${WORK}/backup.tar.age" \
  | age -d -i "${WORK}/age.key" \
  | ik piped restore --from - > "${LOGS}/restore-piped.out" 2> "${LOGS}/restore-piped.err" \
  || die "the pipe failed (logs/backup.err, logs/restore-piped.err)"
[ -s "${WORK}/backup.tar.age" ] || die "the encrypted archive is empty"
BACKUP_ID="$(sed -n 's/^backup id: \([0-9a-f]\{32\}\)$/\1/p' "${LOGS}/backup.err" | tail -n 1)"
[ -n "$BACKUP_ID" ] || die "the backup's last line is not a backup id"
[ "$(tail -n 1 "${LOGS}/backup.err")" = "backup id: ${BACKUP_ID}" ] || die "the backup id is not the backup's last line"
grep -q "(backup id: ${BACKUP_ID})" "${LOGS}/restore-piped.out" || die "the restore does not say the backup's id ${BACKUP_ID}"
grep -q "^Moderation hides, restrictions, protections, role grants and invitations are as they were" "${LOGS}/restore-piped.out" \
  || die "the restore's summary does not say what rolls back"
say "   the backup id ${BACKUP_ID} went through the pipe and came back"

# ---- 4. a restore killed mid-way -------------------------------------------------------------------------------------------
say "4. a restore is killed with SIGKILL mid-way, serve refuses, and the restore is run again"
vol_make killed
PLAIN_BYTES="$(age -d -i "${WORK}/age.key" < "${WORK}/backup.tar.age" | wc -c)"
CUT=$((PLAIN_BYTES / 2))
[ "$CUT" -gt 4096 ] || die "the archive is too small to be cut (${PLAIN_BYTES} bytes)"
mkfifo "${WORK}/feed" "${WORK}/hold"
# The first half of the archive goes in through a pipe, and the pipe then stays open and silent: the restore is reading, with its
# staging directory made, when the kill comes.
(
  set +e +o pipefail
  age -d -i "${WORK}/age.key" < "${WORK}/backup.tar.age" | head -c "$CUT"
  read -r _ < "${WORK}/hold"
) > "${WORK}/feed" &
FEEDER=$!
ik_start killed restore-killed "${WORK}/feed" restore --from -
tries=0
until vol_has killed "data/.restoring/RESTORING"; do
  tries=$((tries + 1))
  [ "$tries" -lt 120 ] || die "the restore did not begin (logs/restore-killed.log)"
  kill -0 "${PIDS[restore-killed]}" 2> /dev/null || die "the restore stopped by itself (logs/restore-killed.log)"
  sleep 0.5
done
sleep 2
kill -0 "${PIDS[restore-killed]}" 2> /dev/null || die "the restore ended before it was killed (logs/restore-killed.log)"
# The first entry of the archive is the store: it is staged when the restore is well into the archive and still not done.
until vol_has killed "data/.restoring/store.sqlite"; do
  tries=$((tries + 1))
  [ "$tries" -lt 240 ] || die "the restore staged nothing of the archive (logs/restore-killed.log)"
  sleep 0.5
done
status=0
ik_kill restore-killed || status=$?
[ "$status" -eq 137 ] || die "the killed restore did not die of SIGKILL (status ${status})"
kill "$FEEDER" 2> /dev/null || true
wait "$FEEDER" 2> /dev/null || true
FEEDER=""
vol_has killed "data/.restoring" || die "a killed restore left no .restoring/"
refusal="$(ik killed serve 2>&1 < /dev/null)" && die "serve started over .restoring/"
[[ "$refusal" == *"a restore did not finish"* ]] || die "serve did not refuse for the unfinished restore: ${refusal}"
say "   serve refused: $(printf '%s' "$refusal" | grep -m 1 'a restore did not finish' | cut -c1-160)"
age -d -i "${WORK}/age.key" < "${WORK}/backup.tar.age" \
  | ik killed restore --from - > "${LOGS}/restore-again.out" 2> "${LOGS}/restore-again.err" \
  || die "the restore, run again, failed (logs/restore-again.err)"
grep -q "(backup id: ${BACKUP_ID})" "${LOGS}/restore-again.out" || die "the second restore does not say the backup's id"
if vol_has killed "data/.restoring"; then die "the restore, run again, left .restoring/"; fi

# ---- 5, 6. serve on each restored volume ------------------------------------------------------------------------------------
say "5. the server is stopped, and serve is started on the restored volumes; 6. health and a page"
ik_stop serve-source
for vol in piped killed; do
  serve_start "$vol" "serve-${vol}"
  [ "$(http_get "serve-${vol}" /-/health)" = "ok" ] || die "/-/health does not answer ok on ${vol}"
  page="$(http_get "serve-${vol}" "/${SLUG}/Home")"
  [[ "$page" == *"$PAGE_TEXT"* ]] || die "the page is not read on the restored volume ${vol}"
  say "   ${vol}: /-/health ok, the page is read"
  ik_stop "serve-${vol}"
done
# ---- 7. a removal (RFC 013; 0.7.0) ------------------------------------------------------------------------------------------
say "7. a wiki with an imported author is made, the author's name is removed for good, the store is compacted, and serve answers"
AUTHOR="Rehearsal Qzmark Author"
BUNDLE="${WORK}/in/bundle"
mkdir -p "${BUNDLE}/pages" "${BUNDLE}/history"
printf 'format: portable-wiki-bundle\nversion: "0.4"\nlicense: CC-BY-SA-4.0\n' > "${BUNDLE}/wiki-bundle.yaml"
printf -- '---\ntitle: Home\nid: home\n---\n\nRevision 3 of the page.\n' > "${BUNDLE}/pages/Home.md"
: > "${BUNDLE}/history/home.jsonl"
for n in 1 2 3; do
  if [ "$n" = 1 ]; then parent=null; else parent="\"r$((n - 1))\""; fi
  printf '{"rev":"r%s","parent":%s,"type":"edit","at":"2025-01-0%sT00:00:00Z","author":{"id":"qa","name":"%s"},"content":"---\\ntitle: Home\\nid: home\\n---\\n\\nRevision %s of the page.\\n"}\n' \
    "$n" "$parent" "$n" "$AUTHOR" "$n" >> "${BUNDLE}/history/home.jsonl"
done
chmod -R a+rX "${WORK}/in"
if [ "$MODE" = "container" ]; then BUNDLE_IN="/rehearsal-in/bundle"; else BUNDLE_IN="$BUNDLE"; fi

# How many files of the volume's data directory hold the name (the repository's objects, the store, its log, the index, the reports).
name_files() {
  if [ "$MODE" = "container" ]; then
    "$ENGINE" run --rm "${CONTAINER_OPTS[@]}" -v "$(vol_name source):${IN_CONTAINER}" --entrypoint grep "$INKLKUNN_IMAGE" \
      -rlF -- "$AUTHOR" "${IN_CONTAINER}/data" 2> /dev/null | wc -l
  else
    { grep -rlF -- "$AUTHOR" "$(vol_path source)/data" 2> /dev/null || true; } | wc -l
  fi
}

ik source wiki import-bundle orchard "$BUNDLE_IN" --name "Orchard" > "${LOGS}/orchard-import.log" 2>&1 \
  || die "the bundle could not be imported (logs/orchard-import.log)"
[ "$(name_files)" -gt 0 ] || die "the name is in no file after the import: the search proves nothing"
ik source wiki remove orchard --list > "${LOGS}/orchard-list.log" 2>&1 || die "wiki remove --list failed (logs/orchard-list.log)"

# A name no change carries: refused, with no digest, and nothing is written.
if printf '%s\n' "Nobody At All" | ik source wiki remove orchard --plan --imported-name - > "${LOGS}/orchard-plan-refused.log" 2>&1; then
  die "a plan for a name no change carries was not refused"
fi
grep -q "There is no digest" "${LOGS}/orchard-plan-refused.log" || die "the refused plan does not say there is no digest"
if grep -qF -- "Nobody At All" "${LOGS}/orchard-plan-refused.log"; then die "the refused plan prints the name it was given"; fi

printf '%s\n' "$AUTHOR" | ik source wiki remove orchard --plan --imported-name - > "${LOGS}/orchard-plan.log" 2>&1 \
  || die "the plan for the author's name failed (logs/orchard-plan.log)"
if grep -qF -- "$AUTHOR" "${LOGS}/orchard-plan.log"; then die "the plan prints the name"; fi
TOKEN="$(sed -n 's/^plan digest: //p' "${LOGS}/orchard-plan.log" | tail -n 1)"
[ -n "$TOKEN" ] || die "the plan prints no digest (logs/orchard-plan.log)"
printf '%s\n' "$AUTHOR" | ik source wiki remove orchard --imported-name - --plan-digest "$TOKEN" > "${LOGS}/orchard-remove.log" 2>&1 \
  || die "the removal failed (logs/orchard-remove.log)"
grep -q "phase 5 of 5" "${LOGS}/orchard-remove.log" && grep -q "finished" "${LOGS}/orchard-remove.log" \
  || die "the removal does not say it finished (logs/orchard-remove.log)"
if grep -qF -- "$AUTHOR" "${LOGS}/orchard-remove.log"; then die "the removal prints the name"; fi
[ "$(name_files)" -eq 0 ] || die "the name is still in $(name_files) file(s) of the data directory after the removal and before the compaction"

ik source compact > "${LOGS}/orchard-compact.log" 2>&1 || die "compact failed (logs/orchard-compact.log)"
[ "$(name_files)" -eq 0 ] || die "the name is in a file of the data directory after the compaction"
ik source status > "${LOGS}/orchard-status.log" 2>&1 || die "status failed (logs/orchard-status.log)"
grep -q "verification: verified" "${LOGS}/orchard-status.log" || die "status does not say the rebuilt wiki is verified (logs/orchard-status.log)"

serve_start source serve-after-removal
[ "$(http_get serve-after-removal /-/health)" = "ok" ] || die "/-/health does not answer ok after the removal"
page="$(http_get serve-after-removal "/orchard/Home")"
[[ "$page" == *"Revision 3 of the page"* ]] || die "the page is not read after the removal"
history="$(http_get serve-after-removal "/orchard/-/history/Home")"
[[ "$history" != *"$AUTHOR"* ]] || die "the history page still says the removed name"
say "   the name was in the data before, is in none of it after the removal and the compaction, and the rebuilt wiki is read"
ik_stop serve-after-removal

say "the operations rehearsal passed (backup id ${BACKUP_ID})"
