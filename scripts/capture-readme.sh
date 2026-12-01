#!/usr/bin/env bash
# Capture the current egui UI using the project's CPU renderer, in isolated demo data.
set -euo pipefail
project_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
demo_dir="$(mktemp -d -t forge-readme-XXXXXX)"
trap 'rm -rf -- "$demo_dir"' EXIT
mkdir -p "$demo_dir/hello-forge/src/com/example" "$project_dir/docs/screenshots"
cat > "$demo_dir/hello-forge/src/com/example/Main.java" <<'JAVA'
package com.example;

import java.util.List;

/** A small Java project opened in Forge. */
public class Main {
    private static final String APP_NAME = "Forge";

    public static void main(String[] args) {
        var names = List.of("Java", "Rust", "Local history");

        System.out.println("Welcome to " + APP_NAME);
        for (String name : names) {
            System.out.println(greet(name));
        }

        int total = names.stream()
                .mapToInt(String::length)
                .sum();
        System.out.println("Total characters: " + total);
    }

    private static String greet(String name) {
        return "Hello, " + name + "!";
    }
}
JAVA
cd "$project_dir"
for mode in editor history; do
    XDG_CONFIG_HOME="$demo_dir/config" XDG_DATA_HOME="$demo_dir/data" \
        FORGE_TEST_EXISTING_PROJECT="$demo_dir/hello-forge" \
        FORGE_PREVIEW_MODE="$mode" FORGE_PREVIEW_PATH="$project_dir/docs/screenshots/forge-$mode.png" \
        cargo test --locked -p ferrite-app app::preview::full_editor_preview -- --ignored --exact
 done
