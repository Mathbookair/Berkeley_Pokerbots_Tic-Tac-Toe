#!/bin/sh
set -eu

cd "$(dirname "$0")"
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) ;;
    *) printf '%s\n' 'Build the native starter on Linux x86-64.' >&2; exit 1 ;;
esac

include=$(mktemp -d)
trap 'rm -rf "$include"' EXIT
mkdir "$include/nlohmann"
header="$include/nlohmann/json.hpp"
if [ -n "${POKERBOTS_JSON_HEADER:-}" ]; then
    cp "$POKERBOTS_JSON_HEADER" "$header"
else
    curl -fsSL --retry 2 https://raw.githubusercontent.com/nlohmann/json/v3.12.0/single_include/nlohmann/json.hpp -o "$header"
fi
printf '%s  %s\n' aaf127c04cb31c406e5b04a63f1ae89369fccde6d8fa7cdda1ed4f32dfc5de63 "$header" |
    sha256sum --check --status

"${CXX:-g++}" -O2 -std=c++17 -Wall -Wextra -Werror -static -I "$include" bot.cpp -o bot
