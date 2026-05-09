# LLAM-rs

Single-crate Rust bindings for the LLAM C runtime.

LLAM-rs gives Rust code Go-like, synchronous concurrency on top of LLAM's
stackful task runtime. You write blocking-looking code with tasks, channels,
select, sleeps, and socket I/O. Managed LLAM tasks park cooperatively instead of
blocking OS worker threads.

LLAM-rs intentionally ships as **one crates.io package**:

```toml
[dependencies]
llam = "0.1.0"
```

The `llam` crate contains:

- Safe Rust wrappers for runtime lifecycle, tasks, channels, sync, time, I/O,
  networking, diagnostics, and task-local storage.
- Raw LLAM C ABI bindings under `llam::sys`.
- A Cargo build script that installs and links the LLAM C SDK automatically.

There is no separate public `llam-sys` or `llam-macros` crate.

## Quick Start

```rust
use std::time::Duration;

fn main() -> llam::Result<()> {
    llam::run(|| {
        let (tx, rx) = llam::channel::bounded::<u64>(16)?;

        for i in 0..4 {
            let tx = tx.clone();
            llam::spawn!(move {
                tx.send(i * 2).expect("send failed");
            });
        }
        drop(tx);

        loop {
            let done = llam::select! {
                recv(rx) -> msg => {
                    println!("received {}", msg.expect("recv failed"));
                    false
                },
                closed(rx) => {
                    true
                },
                after(Duration::from_secs(1)) => {
                    println!("timeout");
                    true
                },
            };
            if done {
                break;
            }
        }

        Ok(())
    })
}
```

For a custom runtime profile:

```rust
fn main() -> llam::Result<()> {
    llam::run_with_profile(llam::Profile::IoLatency, || {
        // managed LLAM task code
        Ok(())
    })
}
```

`#[llam::main]` is intentionally not provided. Rust requires attribute macros to
live in a separate `proc-macro` crate, and LLAM-rs is designed to publish only
the single `llam` crate.

## Build Behavior

By default, `llam` installs the LLAM C SDK during the Cargo build:

```bash
cargo build
```

The build script runs LLAM's release installer and installs into Cargo's private
build output:

```text
target/.../build/llam-*/out/llam-sdk
```

That prefix contains:

```text
include/llam/...
lib/libllam_runtime.a
lib/libllam_runtime.dylib or .so when available
bin/...
share/llam/...
```

To use a fixed install location:

```bash
LLAM_SYS_INSTALL_PREFIX="$HOME/.local/llam" cargo build
```

To use an already installed LLAM SDK:

```bash
LLAM_SYS_PREFIX="$HOME/.local/llam" cargo build
```

Or point directly at include/lib directories:

```bash
LLAM_SYS_INCLUDE_DIR="$HOME/.local/llam/include" \
LLAM_SYS_LIB_DIR="$HOME/.local/llam/lib" \
cargo build
```

## Build Environment

- `LLAM_SYS_PREFIX`: installed LLAM SDK prefix. Must contain `include/` and
  `lib/`.
- `LLAM_SYS_LIB_DIR`: directory containing `libllam_runtime`.
- `LLAM_SYS_INCLUDE_DIR`: include directory to use with `LLAM_SYS_LIB_DIR`.
- `LLAM_SYS_LIB_NAME`: link name. Default: `llam_runtime`.
- `LLAM_SYS_LINK_KIND`: Cargo link kind. Default: `static`.
- `LLAM_SYS_INSTALL_PREFIX`: override the automatic install prefix.
- `LLAM_SYS_INSTALL_VERSION`: LLAM release version to install. Default:
  `1.0.0`.
- `LLAM_SYS_INSTALL_TARGET`: release target, for example `macos-aarch64`,
  `macos-x86_64`, `linux-x86_64`, `linux-aarch64`, or `windows-x86_64`.
- `LLAM_SYS_INSTALL_BASE_URL`: release asset base URL.
- `LLAM_SYS_INSTALL_SCRIPT`: local path or URL for `install.sh` / `install.ps1`.
- `LLAM_SYS_FORCE_INSTALL=1`: reinstall even if the build prefix already looks
  valid.
- `LLAM_SYS_NO_INSTALL=1`: require `LLAM_SYS_PREFIX` or `LLAM_SYS_LIB_DIR`
  instead of running the installer.

## API Map

- `llam::run`, `llam::run_with_profile`: start managed LLAM code.
- `llam::Runtime`, `RuntimeBuilder`, `RuntimeStats`: lifecycle, configuration,
  stats, and runtime handles.
- `llam::spawn!`, `JoinHandle`, `TaskGroup`: stackful task creation and
  structured joins.
- `llam::try_spawn!`, `TaskBatch`: fallible task creation and ordered result
  collection.
- `llam::channel`: typed bounded channels with blocking, timeout, close, and
  select support.
- `llam::select!`: receive/send select with `closed(...)`, `after(...)`, or
  `default`.
- `llam::sync`: LLAM-aware `Mutex` and `Condvar`.
- `llam::blocking`: blocking/offload callback support.
- `llam::net`: TCP, connected UDP, and Unix-domain helpers.
- `llam::io`: raw fd/socket read, write, poll, accept, connect, and owned
  buffers.
- `llam::fs`: Unix file wrapper using LLAM read/write paths.
- `llam::task_local`: typed task-local keys.
- `llam::diagnostics`: runtime dump and stats JSON output.
- `llam::sys`: complete raw C ABI.

## Examples

Examples are Cargo targets, not standalone `rustc` inputs:

```bash
cargo run -p llam --example hello
cargo run -p llam --example tcp_echo
cargo run -p llam --example chat_server -- 7777
cargo run -p llam --example chat_server -- --public 7777
LLAM_CHAT_QUIET=1 cargo run -p llam --example chat_server -- 7777
```

The chat server mirrors LLAM C `examples/server.c`: each client gets a bounded
outbox channel, reader/writer tasks are detached per connection, full input
lines are broadcast as `[client N] ...`, and slow receivers shed queued messages
instead of blocking global fanout.

## Checks

From the repository root:

```bash
cargo fmt --all -- --check
cargo test -p llam
cargo check -p llam --examples
cargo clippy -p llam --examples --tests -- -D warnings
```

Bench and stress helpers:

```bash
cargo run -p llam --bin llam-rs-bench -- 50000
cargo run -p llam --bin llam-rs-stress -- 10 128
cargo bench -p llam --bench runtime_bench
```

## Publishing

Dry-run packaging:

```bash
cargo package -p llam --allow-dirty
cargo publish -p llam --dry-run --allow-dirty
```

Actual publish:

```bash
cargo login <crates.io-token>
cargo publish -p llam
```

## Safety

See `SAFETY.md` for the unsafe boundary audit. Short version: `llam::sys` is raw
and unsafe by design; the safe `llam` layer owns heap payloads across channels,
task trampolines, task-local values, and owned I/O buffers. Direct C handles are
hidden behind RAII wrappers where the C API provides a lifetime contract.

## License
[Apache 2.0](LICENSE)