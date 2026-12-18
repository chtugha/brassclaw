#!/bin/bash
# The GNU release includes configure: do not bootstrap Homebrew build tools on
# hosted Intel macOS, where the formula now builds all prerequisites from source.
set -euo pipefail
[[ "$(uname -s)" == Darwin ]]
: "${RUNNER_TEMP:?RUNNER_TEMP must select the job-owned temporary directory}"
: "${GITHUB_PATH:?GITHUB_PATH must select the job path file}"
version=5.0.3
sha256=941c98ffecdca4bff4bbd1cd6f08fbd18967353affc46521040a999dafbd39a2
build_dir=$(mktemp -d "$RUNNER_TEMP/brassclaw-screen.XXXXXXXX")
prefix="$build_dir/install"
curl --fail --location --retry 2 --connect-timeout 10 --max-time 60 \
  "https://ftp.gnu.org/gnu/screen/screen-$version.tar.gz" -o "$build_dir/screen.tar.gz"
printf '%s  %s\n' "$sha256" "$build_dir/screen.tar.gz" | shasum -a 256 -c -
tar -xzf "$build_dir/screen.tar.gz" -C "$build_dir"
cd "$build_dir/screen-$version"
./configure --prefix="$prefix" --enable-pam
make -j2
# Install only the owned executable. Upstream make install also attempts setuid
# installation and system terminfo; helper regression jobs require neither.
install -d "$prefix/bin"
install -m 755 screen "$prefix/bin/screen"
"$prefix/bin/screen" -v
printf '%s\n' "$prefix/bin" >> "$GITHUB_PATH"
