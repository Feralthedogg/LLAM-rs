# LLAM-rs Examples

Run examples with Cargo from the repository root. Do not compile the files
directly with `rustc`; Cargo resolves the `llam` crate and links the LLAM C
runtime.

```bash
cargo run -p llam --example hello
cargo run -p llam --example attribute_main
cargo run -p llam --example tcp_echo
cargo run -p llam --example chat_server -- 7777
cargo run -p llam --example chat_server -- --public 7777
LLAM_CHAT_QUIET=1 cargo run -p llam --example chat_server -- 7777
cargo run -p llam --example windows_handle_io
```

Local Cargo aliases are also available:

```bash
cargo hello
cargo tcp-echo
cargo chat-server 7777
cargo chat-server --public 7777
```

`windows_handle_io` is a Windows-only raw HANDLE example. On non-Windows
targets it prints a short skip message.

The actual example targets live under `llam/examples/` because `llam` is the
user-facing crate. Procedural macro support lives in `llam-macros` and is
re-exported as `#[llam::main]` and `#[llam::test]`.
