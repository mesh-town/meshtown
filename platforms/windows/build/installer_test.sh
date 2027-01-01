#!/bin/sh
# Checks the argument rules of installer.sh and the program paths in installer.nsi. Needs no makensis and no
# network.
# Usage: platforms/windows/build/installer_test.sh
set -u
DIR="$(cd "$(dirname "$0")" && pwd)"
fail=0

out="$(sh "$DIR/installer.sh" some-gui.exe 2>&1)"
code=$?
if [ "$code" -eq 0 ] || ! printf '%s' "$out" | grep -q '^usage:'; then
  echo "FAIL: one argument must give a usage line and a non-zero code (code $code): $out" >&2
  fail=1
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
: > "$tmp/gui.exe"
out="$(sh "$DIR/installer.sh" "$tmp/gui.exe" "$tmp/missing.exe" 2>&1)"
code=$?
if [ "$code" -eq 0 ] || ! printf '%s' "$out" | grep -q 'window exe not found'; then
  echo "FAIL: a missing window exe must be an error (code $code): $out" >&2
  fail=1
fi

# Each command that installer script $1 runs must start in $SYSDIR or $WINDIR, after its !define names are
# replaced: a short name is searched for next to the installer first. The command must be the first word of its
# line; the arguments of a program, System::Call and !include files are not read.
no_bare_system_program() {
  awk -v script="$1" '
    function unquote(s,  q) {
      q = substr(s, 1, 1)
      if (q != "\047" && q != "`") return s
      s = substr(s, 2)
      if (substr(s, length(s)) == q) s = substr(s, 1, length(s) - 1)
      return s
    }
    function expand(s,  end, name, depth) {
      while (depth++ < 8 && substr(s, 1, 2) == "${") {
        end = index(s, "}")
        name = substr(s, 3, end - 3)
        if (!(name in defined)) break
        s = defined[name] substr(s, end + 1)
      }
      return s
    }
    { sub(/\r$/, "") }
    $1 == "!define" {
      value = $0
      sub(/^[ \t]*!define[ \t]+/, "", value)
      while (sub(/^\/[^ \t]+[ \t]+/, "", value)) {}
      name = value
      sub(/[ \t].*$/, "", name)
      sub(/^[^ \t]+[ \t]*/, "", value)
      defined[name] = unquote(value)
    }
    tolower($1) ~ /^(nsexec::[a-z]+|exec|execwait|execshell|execshellwait)$/ {
      command = $0
      sub(/^[ \t]*[^ \t]+[ \t]+/, "", command)
      while (sub(/^\/[^ \t]+[ \t]+/, "", command)) {}
      if (tolower($1) ~ /^execshell/) sub(/^("[^"]*"|[^ \t]+)[ \t]+/, "", command)
      command = expand(unquote(command))
      if (index(command, "\"$SYSDIR\\") != 1 && index(command, "\"$WINDIR\\") != 1) {
        printf "FAIL: %s:%d: a program without its full path: %s\n", script, NR, $0
        bad = 1
      }
    }
    END { exit bad }
  ' "$1" >&2
}

no_bare_system_program "$DIR/installer.nsi" || fail=1

# The check itself: each of these lines must fail it, where SC is a short name defined again.
for line in \
  'nsExec::Exec `netsh advfirewall reset`' \
  'nsExec::Exec `"netsh.exe" advfirewall reset`' \
  'nsExec::Exec `${SC} delete Name`' \
  'nsExec::ExecToLog /TIMEOUT=5000 `netsh advfirewall reset`' \
  'ExecShell "open" "cmd.exe"' \
  'ExecShellWait "open" "cmd.exe"' \
  "ExecWait 'cmd.exe /c exit'"; do
  printf '%s\n' "!define SC '\"\$SYSDIR\\sc.exe\"'" "!define /redef SC 'sc.exe'" "  $line" > "$tmp/bad.nsi"
  if no_bare_system_program "$tmp/bad.nsi" 2>/dev/null; then
    echo "FAIL: the path check accepts: $line" >&2
    fail=1
  fi
done

# Full paths pass, after an option or a verb too.
printf '%s\n' "!define SC '\"\$SYSDIR\\sc.exe\"'" 'nsExec::Exec `${SC} query`' \
  'nsExec::ExecToLog /TIMEOUT=5000 `"$SYSDIR\sc.exe" query`' 'ExecShell "open" "$SYSDIR\cmd.exe"' > "$tmp/good.nsi"
if ! no_bare_system_program "$tmp/good.nsi"; then
  echo "FAIL: the path check refuses a full path" >&2
  fail=1
fi

# A comment is not a command.
printf '%s\n' '; nsExec::Exec `netsh advfirewall reset`' "  # ExecWait 'cmd.exe'" > "$tmp/comment.nsi"
if ! no_bare_system_program "$tmp/comment.nsi"; then
  echo "FAIL: the path check reads a comment as a command" >&2
  fail=1
fi

[ "$fail" -eq 0 ] && echo "installer_test: ok"
exit "$fail"
