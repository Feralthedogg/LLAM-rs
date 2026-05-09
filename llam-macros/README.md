# llam-macros

Procedural macros for the `llam` Rust bindings.

End users normally depend on `llam`, not on this crate directly:

```toml
[dependencies]
llam = "0.1.4"
```

`llam` re-exports:

- `#[llam::main]`
- `#[llam::test]`

Example:

```rust
#[llam::main(profile = "io_latency")]
fn main() -> llam::Result<()> {
    Ok(())
}
```

Supported profile strings are `balanced`, `release_fast`, `debug_safe`, and
`io_latency`.
