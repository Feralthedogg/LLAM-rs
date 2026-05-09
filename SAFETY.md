# LLAM-rs Safety Notes

LLAM-rs has two layers inside the single `llam` crate.

`llam::sys` is a raw C ABI binding. Calling it directly has the same safety
requirements as calling `include/llam/runtime.h` from C: pointers must be valid,
handles must follow LLAM lifetime rules, and option/stat structs must match the
reported ABI layout.

`llam` is the safe wrapper layer. Its unsafe blocks are limited to these
boundaries:

- Runtime initialization and shutdown: wrapped by `Runtime` and `RuntimeHandle`.
- Task trampolines: `Box<F>` is moved into C, recovered exactly once, and panic
  payloads are caught before crossing the C ABI.
- Structured scopes: scoped task closures may borrow from the caller, but
  `scope`, `try_scope`, and `nursery` join all unjoined scoped tasks before the
  borrowed stack frame can return.
- Blocking callbacks: callback result is boxed and recovered by the waiting
  task.
- Channels/select: typed values are boxed before being sent as `void *`; failed
  sends reclaim the box, selected sends commit ownership to the receiver, and
  channel drop drains buffered boxes before destroy.
- Task-local storage: values are boxed per managed task. Because the C runtime
  does not provide a destructor callback, users should call `take()` or
  `clear()` before task exit when values own resources.
- Owned I/O buffers: `OwnedBuf` releases `llam_io_buffer_t` in `Drop`.
- Socket/fd conversion: accepted descriptors are converted into Rust stream
  types exactly once.
- Error reporting: Windows reads the C runtime `errno` directly because LLAM's C
  ABI reports failures through CRT `errno`, not Win32 `GetLastError`.

Current limitations:

- Windows `llam_fd_t` is a Winsock `SOCKET`, not a file `HANDLE`.
  `llam::fs::File` is available on Windows through LLAM blocking offload so
  ordinary sequential-file offsets stay Rust-compatible. Raw overlapped HANDLE
  integrations are exposed through `llam::io::{read_handle, write_handle,
  poll_handle}` and use the C runtime's HANDLE APIs.
- `llam::select!` and `llam::try_select!` support arbitrary receive/send arms
  plus one `after(...)` or one `default` arm. They intentionally omit Go-style
  fallthrough and reflection.
- LLAM 1.x is still process-singleton at the C runtime layer, so Rust tests use
  a global test lock through `llam::test(...)`.

Regression coverage:

- `llam/tests/layout.rs` validates runtime-reported ABI struct sizes against
  Rust layouts.
- `llam/tests/runtime.rs` covers spawn/join, channel receive/send select,
  task-local values, stats JSON, TCP connect, connected and unconnected UDP,
  structured scopes, Unix sockets, and file wrappers.
- `llam/tests/windows_handle_io.rs` covers raw overlapped HANDLE read/write on
  native Windows CI.
