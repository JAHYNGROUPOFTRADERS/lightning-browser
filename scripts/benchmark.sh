#!/usr/bin/env bash
# LIGHTNING Browser — real PSS/RSS process-tree benchmark helper.
# Measures both the main process AND child WebKit helper processes.
set -euo pipefail

BIN="${1:-./target/release/lightning-browser}"
OUT_DIR="docs/benchmarks"
mkdir -p "$OUT_DIR"
STAMP="$(date +%Y%m%d-%H%M%S)"
REPORT="$OUT_DIR/bench-$STAMP.txt"

if [[ ! -x "$BIN" ]]; then
  echo "Binary not found or not executable: $BIN"
  echo "Build first with: cargo build --release --features gui"
  exit 1
fi

echo "=== LIGHTNING Browser Benchmark ($STAMP) ===" | tee "$REPORT"
echo "Binary: $BIN ($(du -h "$BIN" | awk '{print $1}'))" | tee -a "$REPORT"
uname -a | tee -a "$REPORT"
free -h | tee -a "$REPORT"

START_MS=$(date +%s%3N)
"$BIN" >/dev/null 2>&1 &
ROOT_PID=$!
sleep 3
END_MS=$(date +%s%3N)
echo "Launch+settle window: $((END_MS - START_MS)) ms (includes 3s settle)" | tee -a "$REPORT"

if ps -p "$ROOT_PID" >/dev/null 2>&1; then
  PIDS=$(pstree -p "$ROOT_PID" 2>/dev/null | grep -oE '\([0-9]+\)' | tr -d '()' | sort -u || echo "$ROOT_PID")
  TOTAL_PSS=0
  TOTAL_RSS=0
  echo "--- Process Tree ---" | tee -a "$REPORT"
  for pid in $PIDS; do
    if [[ -r "/proc/$pid/smaps_rollup" ]]; then
      comm=$(cat "/proc/$pid/comm" 2>/dev/null || echo "unknown")
      rss=$(awk '/^Rss:/ {print $2}' "/proc/$pid/smaps_rollup" 2>/dev/null || echo 0)
      pss=$(awk '/^Pss:/ {print $2}' "/proc/$pid/smaps_rollup" 2>/dev/null || echo 0)
      TOTAL_RSS=$((TOTAL_RSS + rss))
      TOTAL_PSS=$((TOTAL_PSS + pss))
      printf "PID %-7s %-24s RSS=%8d KiB  PSS=%8d KiB\n" "$pid" "$comm" "$rss" "$pss" | tee -a "$REPORT"
    fi
  done
  printf "TOTAL: RSS=%.2f MiB  PSS=%.2f MiB\n" "$(awk "BEGIN{print $TOTAL_RSS/1024}")" "$(awk "BEGIN{print $TOTAL_PSS/1024}")" | tee -a "$REPORT"
  kill "$ROOT_PID" 2>/dev/null || true
else
  echo "Process exited before sampling (likely built without --features gui)." | tee -a "$REPORT"
fi

echo "Saved report to $REPORT"
