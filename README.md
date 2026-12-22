# Pulse

[![Tests](https://github.com/zeggais/pulse/actions/workflows/tests.yml/badge.svg?branch=main)](https://github.com/zeggais/pulse/actions/workflows/tests.yml)

Pulse is a macOS activity monitor written in Rust. It samples CPU, memory, disk, and network activity once a second. You can see how much an app uses across all its helper processes, then expand the group to find the process behind a spike.

## Build and run

On macOS, install the Xcode Command Line Tools (`xcode-select --install`) and a current stable [Rust toolchain](https://rustup.rs/). Use a GitHub account with access to this repository.

```sh
git clone https://github.com/zeggais/pulse.git
cd pulse
./build.sh
open Pulse.app
```

[build.sh](build.sh) compiles the release binary with the dependencies in `Cargo.lock`, bundles the icon and executable into `Pulse.app`, and signs the app locally. Quit Pulse before rebuilding. To run directly from source during development, use `cargo run --locked`.

## Investigate a spike

1. Open **Overview** and hover over the graph to compare CPU and memory at the same instant. Click a resource to see its history over 1, 5, or 15 minutes.
2. Press **Space** to freeze the display while you inspect the table. Pulse keeps collecting samples in the background. Press **Space** again to resume.
3. Click a column heading to sort. In **By app**, expand a row to see its helpers. The number in parentheses counts matching processes. Choose **By process** for a flat list.
4. Click a process to see its PID, parent, user, elapsed time, and executable path. **Copy path** copies the executable location when macOS makes it available.

Press **⌘F** to search by name, PID, path, or user. The filter applies before grouping, so group totals reflect only matching processes. Charts still show the whole Mac. From **Network**, search takes you back to **Overview**. **Esc** closes the process details first, then clears the search.

## Read the measurements

| View | Shortcut | What the numbers mean |
| --- | --- | --- |
| Overview | ⌘1 | The graph shows the last minute of CPU and memory use as percentages of total capacity. |
| CPU | ⌘2 | In the table, 100% means one full logical core. On an eight-core Mac, a process at 200% uses a quarter of total CPU capacity. The bar shows that quarter. |
| Memory | ⌘3 | Pulse shows each process's physical memory footprint in binary units (KiB, MiB, GiB). Group totals can mix footprint and resident memory, so they may differ from system memory use. |
| Disk | ⌘4 | Read and write rates sum the processes macOS lets Pulse measure. Free space refers to the Mac's Data volume. |
| Network | ⌘5 | The chart sums interfaces whose names start with `en` or `pdp_ip`. The table lists VPN tunnels separately to avoid counting the same traffic twice. |

Disk and network use decimal units (kB, MB, GB). **RSS** means macOS restricted access to a process and Pulse used `ps` for resident memory and average CPU usage. A dash in a rate column means the measurement is unavailable. An idle process with a measured rate shows `0 B/s`.

Pulse keeps up to 15 minutes of history in memory. Quitting clears the history. The sun and moon button switches between light and dark mode. Pulse saves that choice in `~/Library/Application Support/local.monitor.pulse/theme`.

## Run the tests

Run these commands on macOS from the repository root.

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

The suite checks process grouping and search, chart history, unit conversions, keyboard and mouse controls, and the fallback for restricted processes. A live test takes two samples and checks the test process itself.

The [Tests workflow](.github/workflows/tests.yml) runs `cargo test --locked` on macOS for each commit in a branch push. When you push several commits together, each gets its own job in the [same workflow run](https://github.com/zeggais/pulse/actions/workflows/tests.yml).
