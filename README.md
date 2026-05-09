# LLAM-rs

![crates.io](https://img.shields.io/crates/v/llam)
![docs.rs](https://img.shields.io/docsrs/llam)
![Rust](https://img.shields.io/badge/Rust-1.82%2B-orange)
![Linux](https://img.shields.io/badge/Linux-io_uring-yellow)
![macOS](https://img.shields.io/badge/macOS-kqueue-lightgrey)
![Windows](https://img.shields.io/badge/Windows-IOCP-orange)
![License](https://img.shields.io/badge/license-Apache--2.0-blue)

Rust bindings for the [LLAM](https://github.com/Feralthedogg/LLAM) C runtime.

- Rust crate repository: <https://github.com/Feralthedogg/LLAM-rs>
- C runtime repository: <https://github.com/Feralthedogg/LLAM>

LLAM-rs gives Rust code Go-like, synchronous concurrency on top of LLAM's
stackful task runtime. You write normal blocking-looking Rust code with tasks,
channels, `select!`, sleeps, socket I/O, and synchronization primitives. Under
the hood, managed LLAM tasks park cooperatively so OS worker threads can keep
running other tasks.

```toml
[dependencies]
llam = "0.1.4"
```

The Rust binding is split internally into two crates:

- `llam`: safe Rust API.
- `llam-macros`: procedural macros re-exported by `llam`.

Publish order matters because `llam` depends on the published macro crate for
the same version:

```bash
cargo publish -p llam-macros
cargo package -p llam --no-verify
cargo publish -p llam
```

Users normally depend on `llam` only. The `llam` crate contains raw LLAM C ABI
bindings under `llam::sys` and the automatic LLAM C SDK installer/linker.
`llam` 0.1.4 requires LLAM C SDK 1.0.1 or newer because it exposes the native
HANDLE APIs added in that release.

## What It Feels Like

```rust
use std::time::Duration;

#[llam::main(profile = "io_latency")]
fn main() -> llam::Result<()> {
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
}
```

No `async`, no `await`, no executor handles. `#[llam::main]` starts the runtime,
turns the function body into the first managed LLAM task, and tasks spawned
inside it are scheduled by LLAM.

## Runtime Entry

Use the attribute macro for application entrypoints:

```rust
#[llam::main]
fn main() {
    println!("running inside LLAM");
}
```

Functions can also return `llam::Result<()>`:

```rust
#[llam::main(profile = "io_latency")]
fn main() -> llam::Result<()> {
    Ok(())
}
```

Supported profile strings are `balanced`, `release_fast`, `debug_safe`, and
`io_latency`. You can also pass an expression:

```rust
#[llam::main(profile = llam::Profile::IoLatency)]
fn main() -> llam::Result<()> {
    Ok(())
}
```

The explicit API is still available when a macro is not wanted:

```rust
fn main() -> llam::Result<()> {
    llam::run(|| {
        Ok(())
    })
}
```

Tests can run inside LLAM too:

```rust
#[llam::test(profile = "debug_safe")]
fn channel_roundtrip() -> llam::Result<()> {
    let (tx, rx) = llam::channel::bounded::<u32>(1)?;
    tx.send(42).expect("send failed");
    assert_eq!(rx.recv()?, 42);
    Ok(())
}
```

## Runtime Profiles

Profiles can be selected with `#[llam::main]`, `#[llam::test]`,
`llam::run_with_profile`, or `Runtime::builder().profile(...)`.

| Rust value | Attribute string | Intended use |
| --- | --- | --- |
| `llam::Profile::Balanced` | `"balanced"` | Default general-purpose behavior. |
| `llam::Profile::ReleaseFast` | `"release_fast"` | Lower-overhead release and benchmark runs. |
| `llam::Profile::DebugSafe` | `"debug_safe"` | Conservative testing and failure investigation. |
| `llam::Profile::IoLatency` | `"io_latency"` | I/O-heavy servers and clients. |

```rust
#[llam::main(profile = "io_latency")]
fn main() -> llam::Result<()> {
    Ok(())
}
```

```rust
llam::Runtime::builder()
    .profile(llam::Profile::IoLatency)
    .dynamic_workers(true)
    .lockfree_normq(true)
    .run(|| Ok(()))?;
```

## Runtime Model

LLAM uses stackful tasks managed by a C runtime. A managed task can block on
LLAM-aware operations without blocking the underlying OS worker thread.

Use LLAM-aware APIs inside `llam::run(...)`:

- `llam::spawn!`
- `llam::channel`
- `llam::select!`
- `llam::time::sleep`
- `llam::sync::Mutex`
- `llam::sync::Condvar`
- `llam::net`
- `llam::io`
- `llam::blocking`

Some APIs, such as `llam::net::TcpStream::connect`, also have sensible behavior
outside a managed task, but the core model is: enter LLAM first, then use LLAM
primitives.

`Runtime::builder().create_handle()` exposes LLAM's low-level runtime handle API
for experiments and future multi-runtime work. The safe high-level APIs still
target the active/default LLAM runtime, so application code should prefer
`run`, `run_with_profile`, or `Runtime::builder().run(...)`.

## Build Behavior

By default, building `llam` also installs the LLAM C SDK:

```bash
cargo build
```

The build script runs the LLAM release installer and installs into Cargo's
private build output:

```text
target/.../build/llam-*/out/llam-sdk
```

That prefix contains the C headers and libraries used by the Rust crate:

```text
include/llam/...
lib/libllam_runtime.a
lib/libllam_runtime.dylib or .so when available
bin/...
share/llam/...
```

By default the crate links `libllam_runtime` statically:

```text
LLAM_SYS_LINK_KIND=static
```

Use a fixed automatic install location:

```bash
LLAM_SYS_INSTALL_PREFIX="$HOME/.local/llam" cargo build
```

Use an already installed LLAM SDK:

```bash
LLAM_SYS_PREFIX="$HOME/.local/llam" cargo build
```

Point directly at include/lib directories:

```bash
LLAM_SYS_INCLUDE_DIR="$HOME/.local/llam/include" \
LLAM_SYS_LIB_DIR="$HOME/.local/llam/lib" \
cargo build
```

Disable automatic install and require an explicit SDK:

```bash
LLAM_SYS_NO_INSTALL=1 LLAM_SYS_PREFIX="$HOME/.local/llam" cargo build
```

## Build Environment

| Variable | Meaning |
| --- | --- |
| `LLAM_SYS_PREFIX` | Installed LLAM SDK prefix. Must contain `include/` and `lib/`. |
| `LLAM_SYS_LIB_DIR` | Directory containing `libllam_runtime`. |
| `LLAM_SYS_INCLUDE_DIR` | Include directory to use with `LLAM_SYS_LIB_DIR`. |
| `LLAM_SYS_LIB_NAME` | Link name. Default: `llam_runtime`. |
| `LLAM_SYS_LINK_KIND` | Cargo link kind. Default: `static`. |
| `LLAM_SYS_INSTALL_PREFIX` | Override the automatic install prefix. |
| `LLAM_SYS_INSTALL_VERSION` | LLAM release version to install. Default: `1.0.1`. |
| `LLAM_SYS_INSTALL_TARGET` | Explicit release target. Examples: `macos-aarch64`, `macos-x86_64`, `linux-x86_64`, `linux-aarch64`, `windows-x86_64`. |
| `LLAM_SYS_INSTALL_BASE_URL` | Release asset base URL. |
| `LLAM_SYS_INSTALL_SCRIPT` | Local path or URL for `install.sh` / `install.ps1`. |
| `LLAM_SYS_FORCE_INSTALL=1` | Reinstall even if the build prefix already looks valid. |
| `LLAM_SYS_NO_INSTALL=1` | Do not run the installer. Require `LLAM_SYS_PREFIX` or `LLAM_SYS_LIB_DIR`. |

## Tasks

Spawn stackful LLAM tasks with `spawn!`:

```rust
fn main() -> llam::Result<()> {
    llam::run(|| {
        let handle = llam::spawn!({
            21 * 2
        });

        assert_eq!(handle.join().expect("task failed"), 42);
        Ok(())
    })
}
```

Use `try_spawn!` when spawn failure should be returned instead of panicking:

```rust
let handle = llam::try_spawn!({ 5u32 })?;
assert_eq!(handle.join().expect("join failed"), 5);
```

Tune task options:

```rust
let token = llam::CancelToken::new()?;

let handle = llam::try_spawn!(
    class = llam::TaskClass::Latency,
    stack = llam::StackClass::Large,
    cancel = token,
    move {
        "done"
    }
)?;

assert_eq!(handle.join().unwrap(), "done");
```

Use `CancelScope` when several tasks should observe the same cancellation
request:

```rust
let scope = llam::CancelScope::new()?;
let token = scope.token();

let handle = scope.try_spawn(move || {
    while !token.is_cancelled() {
        llam::task::yield_now();
    }
    "stopped"
})?;

scope.cancel()?;
assert_eq!(handle.join().unwrap(), "stopped");
```

`CancelScope::new()` cancels on drop. Use `CancelScope::detached()` or
`.with_cancel_on_drop(false)` when the token must outlive the scope object.
The scope propagates cancellation only; keep `JoinHandle`s when child
completion must be observed.

Use `scope` or `try_scope` when child tasks should be structurally joined before
the caller continues. Scoped tasks may borrow from the caller:

```rust
let name = String::from("llam");
let len = llam::try_scope(|scope| {
    let task = scope.spawn(|| name.len());
    task.join().expect("scoped task failed")
})?;
assert_eq!(len, 4);
```

Use `nursery` when the group also needs cooperative cancellation:

```rust
llam::nursery(|nursery| {
    let token = nursery.token();
    let task = nursery.try_spawn(move || {
        while !token.is_cancelled() {
            llam::task::yield_now();
        }
        "stopped"
    })?;

    nursery.cancel()?;
    assert_eq!(task.join().unwrap(), "stopped");
    Ok(())
})?;
```

Unjoined scoped or nursery tasks are joined automatically before the scope
returns. `nursery` requests cancellation before joining children when the
closure returns `Err` or panics. Call `nursery.cancel()` explicitly for
long-running workers that should stop on normal scope exit.

For many related tasks, use `TaskGroup`:

```rust
let mut group = llam::TaskGroup::new()?;
for i in 0..8 {
    group.spawn(move || {
        println!("task {i}");
    })?;
}
group.join()?;
```

For typed result collection, use `TaskBatch<T>`. `join()` stops on the first
task error; `join_results()` returns every task result independently:

```rust
let mut batch = llam::TaskBatch::new();
batch.spawn(|| 1u32)?;
batch.spawn(|| 2u32)?;

let values = batch.join()?;
assert_eq!(values, vec![1, 2]);
```

## Channels

Typed bounded channels move Rust values through LLAM's pointer-valued C channel.
The wrapper owns the boxes and reclaims them on failed sends or channel drop.

```rust
let (tx, rx) = llam::channel::bounded::<String>(32)?;

llam::spawn!(move {
    tx.send("hello".to_string()).unwrap();
});

assert_eq!(rx.recv()?, "hello");
```

Useful operations:

```rust
tx.send(value)
tx.try_send(value)
tx.send_timeout(value, Duration::from_millis(10))
tx.close()

rx.recv()
rx.try_recv()
rx.recv_timeout(Duration::from_millis(10))
rx.recv_option()
```

`recv()` returns `EPIPE` on close. `recv_option()` returns `Ok(None)` on close.

## Select

`llam::select!` supports receive, send, close, timeout, and default arms:

```rust
let selected = llam::select! {
    recv(rx) -> msg => {
        println!("received {:?}", msg);
        "recv"
    },
    send(tx, 7u32) => {
        "send"
    },
    after(Duration::from_millis(50)) => {
        "timeout"
    },
};

println!("{selected}");
```

Closed channel handling:

```rust
let done = llam::select! {
    recv(rx) -> msg => {
        println!("value = {:?}", msg);
        false
    },
    closed(rx) => {
        true
    },
};
```

Default arm:

```rust
let ready = llam::select! {
    recv(rx) -> value => {
        let _ = value;
        true
    },
    default => {
        false
    },
};
```

`select!` accepts either one `after(...)` arm or one `default` arm, not both.
Use `try_select!` when backend errors should be returned instead of panicking:

```rust
let value = llam::try_select! {
    recv(rx) -> value => value?,
    default => 0,
}?;
```

Advanced FFI-style integrations can call unsafe `llam::channel::select_raw`
with caller-built `llam::sys::llam_select_op_t` arrays when they need direct
access to the selected index and per-operation `result_errno`.

## Time

```rust
llam::time::sleep(Duration::from_millis(10))?;

let deadline = llam::time::deadline_after(Duration::from_secs(1));
llam::time::sleep_until(deadline)?;
```

Deadlines use LLAM's monotonic nanosecond clock:

```rust
let now = llam::time::now_ns();
```

## Mutex And Condvar

Use LLAM-aware synchronization primitives when waiting inside managed tasks:

```rust
let value = llam::sync::Mutex::new(0usize)?;
{
    let mut guard = value.lock()?;
    *guard += 1;
}
```

Condition variable:

```rust
let state = llam::sync::Mutex::new(false)?;
let cond = llam::sync::Condvar::new()?;

{
    let mut ready = state.lock()?;
    while !*ready {
        ready = cond.wait(ready)?;
    }
}
```

Like standard condition variables, wait in a predicate loop.

## Blocking Work

Use `llam::blocking::call` for work that should run outside the cooperative
scheduler path:

```rust
let result = llam::blocking::call(|| {
    std::fs::read_to_string("config.toml")
})?;

let text = result.expect("blocking closure panicked")?;
```

Use `BlockingRegion` for manual enter/leave:

```rust
let _region = llam::blocking::BlockingRegion::enter()?;
// blocking operation here
```

## Networking

TCP listener:

```rust
use std::io::{Read, Write};

fn main() -> llam::Result<()> {
    llam::run_with_profile(llam::Profile::IoLatency, || {
        let listener = llam::net::TcpListener::bind("127.0.0.1:9090")?;

        loop {
            let (mut stream, peer) = listener.accept()?;
            println!("accepted {peer:?}");

            llam::spawn!(move {
                let mut buf = [0u8; 4096];
                loop {
                    let n = match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(_) => break,
                    };
                    if stream.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
            });
        }
    })
}
```

TCP client:

```rust
use std::io::{Read, Write};

let mut stream = llam::net::TcpStream::connect("127.0.0.1:9090")?;
stream.write_all(b"ping")?;

let mut buf = [0u8; 4];
stream.read_exact(&mut buf)?;
```

Wrap existing std sockets:

```rust
let std_listener = std::net::TcpListener::bind("127.0.0.1:0")?;
let listener = llam::net::TcpListener::from_std(std_listener)?;

let std_udp = std::net::UdpSocket::bind("127.0.0.1:0")?;
let udp = llam::net::UdpSocket::from_std(std_udp)?;
```

Connected UDP:

```rust
let a = llam::net::UdpSocket::bind("127.0.0.1:0")?;
let b = llam::net::UdpSocket::bind("127.0.0.1:0")?;

a.connect(b.local_addr()?)?;
b.connect(a.local_addr()?)?;

a.send(b"pong")?;

let mut buf = [0u8; 4];
b.recv(&mut buf)?;
```

Unconnected UDP:

```rust
let a = llam::net::UdpSocket::bind("127.0.0.1:0")?;
let b = llam::net::UdpSocket::bind("127.0.0.1:0")?;

a.send_to(b"datagram", b.local_addr()?)?;

let mut buf = [0u8; 64];
let (n, peer) = b.recv_from(&mut buf)?;
println!("received {:?} from {peer}", &buf[..n]);
```

Unix-domain sockets are Unix-only. `llam::fs::File` is available on Unix and
Windows. Unix file wrappers use LLAM fd operations; Windows file wrappers keep
standard sequential-file semantics through LLAM blocking offload. Raw overlapped
HANDLE integrations can use `llam::io::{read_handle, write_handle, poll_handle}`
directly.

## Raw I/O

`llam::io` exposes LLAM-aware raw descriptor/socket operations:

```rust
let mut buf = [0u8; 1024];
let n = llam::io::read(fd, &mut buf)?;

let written = llam::io::write(fd, &buf[..n])?;

let ready = llam::io::poll_fd(fd, llam::io::READABLE, 1000)?;
```

Raw platform HANDLE operations:

```rust
#[cfg(windows)]
{
    use std::os::windows::io::AsRawHandle;

    let file = std::fs::File::open(r"\\.\pipe\example")?;
    let handle = file.as_raw_handle() as llam::io::Handle;

    let ready = llam::io::poll_handle(handle, llam::io::READABLE, 0)?;
    println!("handle ready={}", ready.revents);
}
```

On Windows these helpers target explicitly overlapped pipe/device/custom HANDLE
integrations. `llam::fs::File` intentionally stays on blocking offload for
ordinary sequential files so Rust `Read`/`Write` offset semantics remain
predictable.

The repository also includes a Windows-only raw HANDLE example:

```bash
cargo run -p llam --example windows_handle_io
```

Accept with peer address:

```rust
let accepted = llam::io::accept_with_addr(listener_fd)?;
println!("accepted fd={:?} peer={:?}", accepted.fd, accepted.addr);
```

Owned buffers:

```rust
if let Some(buf) = llam::io::read_owned(fd, 4096)? {
    println!("{} bytes", buf.as_slice().len());
}
```

## Task-Local Storage

Task-local values are scoped to the current managed LLAM task:

```rust
let key = llam::TaskLocalKey::<String>::new()?;

key.set("root".to_string())?;
assert_eq!(key.get_cloned()?.as_deref(), Some("root"));

let value = key.with("scoped".to_string(), || {
    key.get_cloned().unwrap().unwrap()
})?;
assert_eq!(value, "scoped");
assert_eq!(key.get_cloned()?.as_deref(), Some("root"));

assert_eq!(key.replace("next".to_string())?.as_deref(), Some("root"));
assert!(key.is_set()?);
assert_eq!(key.get_cloned_or_default()?, "next");
```

`with()` and `bind()` are nest-safe and restore the previous value. A guard can
also be restored explicitly with `guard.restore()` or cleared with
`guard.clear()`.

If task-local values own resources, call `take()` or `clear()` before task exit.
The C runtime stores raw pointers and does not provide a destructor hook.

## Diagnostics

ABI information:

```rust
let abi = llam::AbiInfo::load()?;
println!("LLAM ABI {}.{}", abi.abi_major(), abi.abi_minor());
println!("runtime {}", abi.runtime_name());
println!("platform {}", abi.platform_name());
```

Runtime stats:

```rust
llam::run(|| {
    let runtime = llam::Runtime::init()?;
    let stats = runtime.stats()?;
    println!("ctx switches = {}", stats.ctx_switches());
    println!("io submits = {}", stats.io_submits());
    println!("active workers = {}", stats.active_workers());
    runtime.shutdown();
    Ok(())
})?;
```

`RuntimeStats` exposes getters for the full LLAM stats struct, including
scheduling, blocking, I/O, idle spin, worker, queue, opaque-blocking, and
direct-yield handoff counters. Use `stats.raw()` for exact ABI-level access.

On Unix, write stats JSON:

```rust
let file = std::fs::File::create("llam-stats.json")?;
llam::diagnostics::write_stats_json(&file)?;
```

## Examples

Examples are Cargo targets, not standalone `rustc` inputs:

```bash
cargo run -p llam --example hello
cargo run -p llam --example attribute_main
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

## Platform Notes

Current intended targets follow LLAM C runtime releases:

- macOS arm64
- macOS x86_64
- Linux x86_64
- Linux aarch64
- Windows x86_64

Unix-domain sockets are Unix-only. Windows `llam_fd_t` is a Winsock `SOCKET`,
not a file `HANDLE`. Use `llam::io::Handle` plus `read_handle`, `write_handle`,
and `poll_handle` for raw HANDLE integrations; `llam::fs::File` uses blocking
offload for ordinary sequential-file semantics.

Connected UDP and unconnected `recv_from`/`send_to` helpers are supported.

LLAM 1.x is process-singleton at the C runtime layer. Do not try to run multiple
independent global runtimes in one process.

## Troubleshooting

### The build downloads LLAM every time

Set a stable install prefix:

```bash
LLAM_SYS_INSTALL_PREFIX="$HOME/.local/llam" cargo build
```

Or install LLAM once and reuse it:

```bash
LLAM_SYS_PREFIX="$HOME/.local/llam" cargo build
```

### Automatic install is not allowed in CI

Provide an SDK and disable automatic install:

```bash
LLAM_SYS_NO_INSTALL=1 \
LLAM_SYS_PREFIX="$HOME/.local/llam" \
cargo test -p llam
```

### Cross-building

Automatic installation is host-oriented. For cross builds, provide a matching
prebuilt SDK:

```bash
LLAM_SYS_INCLUDE_DIR="/path/to/target/include" \
LLAM_SYS_LIB_DIR="/path/to/target/lib" \
cargo build --target <target-triple>
```

### Link kind

Static is the default:

```bash
LLAM_SYS_LINK_KIND=static cargo build
```

Dynamic linking requires a matching dynamic LLAM runtime discoverable by the
loader at runtime:

```bash
LLAM_SYS_LINK_KIND=dylib LLAM_SYS_PREFIX="$HOME/.local/llam" cargo build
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
