#!/bin/sh
# Installs the real Gauge for the integration tests: the gauge CLI, the html-report and
# json-report plugins and the Java runner, all built from their sources. Go modules come
# through the Go module proxy and Java libraries from Maven Central, so nothing is
# downloaded from GitHub releases or downloads.gauge.org (not reachable from everywhere).
#
#   integration/gauge/setup.sh [directory]      default: ~/gauge-tools
#
# Afterwards: PATH=<directory>/bin:$PATH and GAUGE_HOME=<directory>/home.
# Needs: go 1.22+, a JDK 11+, mvn.
set -eu
TOOLS=${1:-$HOME/gauge-tools}
GAUGE=v1.6.44
mkdir -p "$TOOLS/bin" "$TOOLS/src" "$TOOLS/home/plugins" "$TOOLS/home/config"
export GOFLAGS=-mod=mod GOBIN="$TOOLS/bin"

[ -x "$TOOLS/bin/gauge" ] || go install "github.com/getgauge/gauge@$GAUGE"

# source <module> <revision>: a writable copy of a module's source, its path on stdout.
source_of() {
  dir=$(cd "$TOOLS/src" && go mod download -json "$1@$2" | sed -n 's/.*"Dir": "\(.*\)".*/\1/p')
  rm -rf "$TOOLS/src/$3" && cp -r "$dir" "$TOOLS/src/$3" && chmod -R u+w "$TOOLS/src/$3"
  echo "$TOOLS/src/$3"
}
version_of() { sed -n 's/.*"version": *"\(.*\)".*/\1/p' "$1" | head -1; }

for plugin in html-report:github.com/getgauge/html-report json-report:github.com/getgauge-contrib/json-report; do
  name=${plugin%%:*}
  src=$(source_of "${plugin#*:}" master "$name")
  to="$TOOLS/home/plugins/$name/$(version_of "$src/plugin.json")"
  mkdir -p "$to/bin"
  (cd "$src" && go build -o "$to/bin/$name" .)
  cp "$src/plugin.json" "$to/"
  [ -d "$src/themes" ] && cp -r "$src/themes" "$to/"
  echo "installed $name $(version_of "$src/plugin.json")"
done

src=$(source_of github.com/getgauge/gauge-java master java)
version=$(version_of "$src/java.json")
to="$TOOLS/home/plugins/java/$version"
mkdir -p "$to/libs"
(cd "$src" && go build -o "$to/gauge-java" .)
cp "$src/java.json" "$to/"
# The runner's library and what it depends on, from Maven Central.
mvn -q -B dependency:copy-dependencies -f "$src/pom.xml" -DincludeScope=runtime -DoutputDirectory="$to/libs"
mvn -q -B dependency:copy -Dartifact="com.thoughtworks.gauge:gauge-java:$version" -DoutputDirectory="$to/libs"
echo "installed java $version"

# No usage statistics, no update check: the tests must not call out.
cat > "$TOOLS/home/config/gauge.properties" <<PROPS
gauge_repository_url = https://downloads.gauge.org/plugin
runner_connection_timeout = 30000
plugin_connection_timeout = 10000
plugin_kill_timeout = 4000
runner_request_timeout = 30000
ide_request_timeout = 30000
check_updates = false
allow_insecure_download = false
PROPS
PATH="$TOOLS/bin:$PATH" GAUGE_HOME="$TOOLS/home" gauge version
