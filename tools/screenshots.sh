#!/bin/bash
# Make the pictures in docs/images without a visible window.
# It runs Whisker inside a headless gamescope session, with a private HOME and
# config folder, so your own settings and session are not read or changed.
# Needs: gamescope, xdotool, xprop, ImageMagick, and a release build.
# Usage: tools/screenshots.sh   (run it from the repository folder)
set -euo pipefail

if [ -z "${WHISKER_SHOT_INNER:-}" ]; then
    root=$(pwd)
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    cat > "$work/main.rs" <<'RS'
use std::collections::HashMap;

/// Count how often each word appears in a text.
fn word_count(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word.to_lowercase()).or_insert(0) += 1;
    }
    counts
}

fn main() {
    let text = "the quick brown fox jumps over the lazy dog";
    let counts = word_count(text);
    for (word, n) in &counts {
        println!("{word}: {n}");
    }
}
RS
    printf 'Shopping list\n- bread\n- tea\n- oranges\n' > "$work/notes.txt"
    printf '# Plan\n\n1. Write the first draft\n2. Check the facts\n3. Send it\n' > "$work/todo.md"
    mkdir -p "$work/shots"
    WHISKER_SHOT_INNER=1 WORK="$work" ROOT="$root" \
        gamescope --backend headless -W 1280 -H 800 -- "$0"
    mkdir -p docs/images
    for f in "$work"/shots/*.png; do
        magick "$f" -strip -colors 128 "PNG8:docs/images/$(basename "$f")"
    done
    exit 0
fi

# Inner part: runs inside gamescope.
export HOME="$WORK/home" XDG_CONFIG_HOME="$WORK/cfg" XDG_SESSION_TYPE=x11
mkdir -p "$HOME"
unset WAYLAND_DISPLAY
cd "$WORK"
bin="$ROOT/target/release/whisker"

shot() {
    rm -f /tmp/gamescope.png
    xprop -root -f GAMESCOPECTRL_REQUEST_SCREENSHOT 32c -set GAMESCOPECTRL_REQUEST_SCREENSHOT 1
    sleep 2
    cp /tmp/gamescope.png "$WORK/shots/$1.png"
}
# start DARK SCHEME: DARK is true or false, SCHEME is a colour scheme name or empty.
start() {
    rm -rf "$XDG_CONFIG_HOME"
    mkdir -p "$XDG_CONFIG_HOME/dev.lapinux.Whisker" "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicTheme.Mode/v1"
    printf '{"scheme":"%s"}' "$2" > "$XDG_CONFIG_HOME/dev.lapinux.Whisker/settings.json"
    echo "$1" > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"
    "$bin" notes.txt todo.md main.rs > "$WORK/whisker.log" 2>&1 &
    pid=$!
    sleep 7
    win=$(xdotool search --class whisker | head -1)
    xdotool windowfocus "$win"
}
stop() { kill "$pid"; wait "$pid" 2>/dev/null || true; sleep 1; }

start false ""
shot editor-light
xdotool mousemove --window "$win" 600 300; sleep 0.6; xdotool click 3; sleep 1.5
shot right-click-menu
xdotool key Escape; sleep 1
xdotool key ctrl+f; sleep 1; xdotool type --delay 80 word; xdotool key Return; sleep 1
shot find-and-mark
stop

start true ""; sleep 2
shot editor-dark
stop

start false "base16-ocean.dark"
shot scheme-ocean
stop

start false "Solarized (light)"
shot scheme-solarized-light
stop
