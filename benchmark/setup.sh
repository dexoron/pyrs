#!/usr/bin/env bash
# Optional Linux x86_64 tools, kept outside the workspace sources.
set -euo pipefail
base="$(cd "$(dirname "$0")" && pwd)"
tools="$base/../target/bench-tools"
mkdir -p "$tools/bin"
cd "$tools"
fetch() {
    local url="$1" file="$2" digest="$3"
    if [[ ! -f "$file" ]]; then
        curl --fail --location --retry 2 "$url" -o "$file.part"
        mv "$file.part" "$file"
    fi
    echo "$digest  $file" | sha256sum -c -
}
fetch https://repo.maven.apache.org/maven2/com/google/code/gson/gson/2.13.2/gson-2.13.2.jar gson.jar dd0ce1b55a3ed2080cb70f9c655850cda86c206862310009dcb5e5c95265a5e0
if ! command -v imre >/dev/null && [[ ! -x bin/imre ]]; then
    name=imre-x86_64-unknown-linux-gnu
    fetch "https://github.com/astral-experiments/imre/releases/download/0.2.2/$name.tar.gz" "$name.tar.gz" 9079e98a91943a4d82931bc38b396c2da628b2185f2a735238c1bc9d5937ee4e
    tar -xzf "$name.tar.gz"
    ln -s "../$name/imre" bin/imre
fi
if ! command -v rustpython >/dev/null && [[ ! -x bin/rustpython ]]; then
    url=https://github.com/RustPython/RustPython/releases/download/2026-12-28-main-114
    name=rustpython-release-Linux-x86_64-unknown-linux-gnu
    fetch "$url/$name" "$name" c30687fbc581db077f1d415445d73093eda196c1ff3403996fa600be280cafed
    fetch "$url/rustpython-lib.zip" rustpython-lib.zip 993b07dc94ed0446b904478f01d94fd2d0ae3f1413c63e88af431e4eda0f616a
    unzip -qo rustpython-lib.zip -d rustlib
    chmod +x "$name"
    ln -s "../$name" bin/rustpython
fi
if ! command -v codon >/dev/null && [[ ! -x bin/codon ]]; then
    fetch https://github.com/exaloop/codon/releases/download/v0.20.9/codon-linux-x86_64.tar.gz codon.tar.gz 0ef21145d26bb16e0667af95e227f5dbb40503be9ab75e8996768dc62a469d46
    mkdir -p codon
    tar -xzf codon.tar.gz --strip-components=1 -C codon
    ln -s ../codon/bin/codon bin/codon
fi
for runtime in 3.12 3.14 3.15 pypy@3.12 graalpy; do
    uv python find --offline "$runtime" || uv python install --no-bin "$runtime"
done
