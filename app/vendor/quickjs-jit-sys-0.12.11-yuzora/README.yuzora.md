# Yuzora: 64-bit size_t on Windows

This directory is `quickjs-jit-sys` 0.12.11 (MIT) from
https://github.com/longbridge/quickjs-jit at rev
`96593cd7a54440ac060a391b8baea7e9a3cf1393`, the rev `quickjs-jit` and the vendored
`quickjs-jit-runtime` pin. It holds the `sys/` files the crate's `include` list names,
plus the repository's `LICENSE`. `app/Cargo.toml` puts it in place of the git crate.

## The change

`src/bindings/x86_64-pc-windows-msvc.rs`, `aarch64-pc-windows-msvc.rs` and
`x86_64-pc-windows-gnu.rs` were byte-for-byte copies of the Linux bindings, so they
declared `size_t` as `c_ulong`: 64 bits on Linux and macOS, 32 bits on Windows. It is
the only type in them whose width depends on the platform. Each now declares
`c_ulonglong`, marked `yuzora:`.

QuickJS writes a full 64-bit `size_t` through each `size_t *` Rust passes it, into a
32-bit variable, so on Windows:

- `TypedArray::as_bytes` and `as_ref` (three such variables for
  `JS_GetTypedArrayBuffer`) read back a length of 0: every byte view of a `Uint8Array`
  was empty. In mods, `Buffer.from(u8)`, `buf.toString()` and `Buffer.concat` saw no
  bytes. The chat stayed on "Starting the chat service…" because of it.
- `ArrayBuffer` byte access (`JS_GetArrayBuffer`) and every JS string read into Rust
  (`JS_ToCStringLen`) wrote 4 bytes past the variable, on the stack.

## When to drop it

Upstream declares `c_ulonglong` from `de5d9bd16` (2026-11-03, the rquickjs 0.14 /
quickjs-ng 0.16 base). Remove this directory and its `[patch]` line once `quickjs-jit`
is pinned at or after that commit, after checking `type size_t` in the Windows
bindings of the new rev.
