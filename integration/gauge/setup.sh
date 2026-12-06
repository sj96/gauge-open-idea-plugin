#!/bin/sh
# Installs the real Gauge for the integration tests: the gauge CLI, the html-report and
# json-report plugins and the Java, JavaScript, Python, Ruby, Go and TypeScript runners,
# all built from their sources. Go modules come through the Go module proxy, Java
# libraries from Maven Central and the runners' own libraries from npm, PyPI and
# rubygems, so nothing is downloaded from GitHub releases or downloads.gauge.org (not
# reachable from everywhere).
#
#   integration/gauge/setup.sh [directory]      default: ~/gauge-tools
#
# Afterwards: PATH=<directory>/bin:$PATH and GAUGE_HOME=<directory>/home.
# Needs: go 1.22+ (it fetches the newer toolchain a runner asks for), a JDK 11+, mvn,
# node 20+ with npm, python3 with venv, ruby 3.3+ with gem and bundler.
#
# What a project in each language still needs of its own:
#   js      nothing
#   python  GAUGE_PYTHON_COMMAND=<directory>/python-venv/bin/python (environment, or
#           env/default/python.properties; an absolute path, the runner starts in its
#           plugin folder), or any python that has getgauge of the runner's version
#   ruby    a Gemfile with gem "gauge-ruby", and `bundle install`
#   go      a go.mod that requires github.com/getgauge-contrib/gauge-go
#   ts      a package.json with gauge-ts, ts-node and typescript, and `npm install`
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
version_of() { sed -n 's/.*"version" *: *"\([^"]*\)".*/\1/p' "$1" | head -1; }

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

# The language runners below are laid out as their own build scripts lay out the archive
# that `gauge install` would download. The Go module proxy keeps no executable bits and
# no git submodules, hence the chmod and the separate gauge-proto.

# JavaScript: the runner is the repository itself (scripts/install.js lists what goes in)
# with its npm dependencies and the .proto files it reads when it starts.
src=$(source_of github.com/getgauge/gauge-js master js)
proto=$(source_of github.com/getgauge/gauge-proto master gauge-proto)
version=$(version_of "$src/js.json")
to="$TOOLS/home/plugins/js/$version"
rm -rf "$to" && mkdir -p "$to/gauge-proto"
for file in src skel index.js index.bat debug.bat js.json package.json package-lock.json .npmrc; do
  cp -r "$src/$file" "$to/"
done
cp "$proto"/*.proto "$to/gauge-proto/"
chmod +x "$to/index.js"
# What js.json itself runs after an install.
(cd "$to" && npm ci --omit=dev --silent --ignore-scripts)
echo "installed js $version"

# Python: the start scripts (build.py lists them), and the getgauge library of the same
# version from PyPI. The library goes into a virtual environment of its own: start.sh
# would otherwise `pip install --user` it into whatever python it finds, on the first run.
src=$(source_of github.com/getgauge/gauge-python master python)
version=$(version_of "$src/python.json")
to="$TOOLS/home/plugins/python/$version"
rm -rf "$to" && mkdir -p "$to"
for file in skel python.json check_and_install_getgauge.py start.py start.sh start.bat; do
  cp -r "$src/$file" "$to/"
done
chmod +x "$to/start.sh"
[ -x "$TOOLS/python-venv/bin/python" ] || python3 -m venv "$TOOLS/python-venv"
"$TOOLS/python-venv/bin/python" -m pip install -q --disable-pip-version-check "getgauge==$version"
echo "installed python $version"

# Ruby: a Go launcher (it runs `bundle exec ruby -e "require 'gauge_runtime'"` in the
# project) and the files build/make.go copies; the runner itself is the gauge-ruby gem.
src=$(source_of github.com/getgauge/gauge-ruby master ruby)
version=$(version_of "$src/ruby.json")
to="$TOOLS/home/plugins/ruby/$version"
rm -rf "$to" && mkdir -p "$to/bin" "$to/skel/env"
(cd "$src" && go build -o "$to/bin/gauge-ruby" gauge-ruby.go)
cp "$src/ruby.json" "$src/notice.md" "$to/"
cp "$src/skel/step_implementation.rb" "$src/skel/Gemfile" "$src/skel/.gitignore" "$to/skel/"
cp "$src/skel/env/ruby.properties" "$to/skel/env/"
gem list -i gauge-ruby -v "$version" >/dev/null || gem install --no-document gauge-ruby -v "$version"
echo "installed ruby $version"

# Go: one binary; it compiles the project, which gets the runner's library as a Go module.
src=$(source_of github.com/getgauge-contrib/gauge-go master go)
version=$(version_of "$src/go.json")
to="$TOOLS/home/plugins/go/$version"
rm -rf "$to" && mkdir -p "$to/bin" "$to/skel"
(cd "$src" && go build -o "$to/bin/gauge-go" .)
cp "$src/go.json" "$to/"
cp "$src/stepImpl/stepImplementation.go" "$to/skel/"
echo "installed go $version"

# TypeScript: only a launcher (gauge-ts/build.sh lists the files); it runs ts-node and the
# gauge-ts package that the project has in its node_modules. Its default branch is main.
src=$(source_of github.com/getgauge/gauge-ts main ts)
version=$(version_of "$src/gauge-ts/ts.json")
to="$TOOLS/home/plugins/ts/$version"
rm -rf "$to" && mkdir -p "$to"
cp "$src/gauge-ts/ts.json" "$src/gauge-ts/launcher.mjs" "$src/gauge-ts/launcher.bat" "$src/gauge-ts/launcher-runner.cjs" "$to/"
chmod +x "$to/launcher.mjs"
echo "installed ts $version"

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
