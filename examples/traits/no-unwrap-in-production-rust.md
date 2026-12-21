---
name: no-unwrap-in-production-rust
subject: Fallible Option and Result handling in Rust production code.
requirement: >-
  Avoid calling `.unwrap()` or `.expect()` on fallible values in non-test
  production code. Propagate errors with `?` or handle missing values explicitly,
  unless operating on a compile-time constant or an invariant clearly justified
  inline.
applicability: Non-test Rust source files (excludes `#[cfg(test)]` modules and test helpers).
purpose: Prevent unexpected runtime panics in production binaries and services.
paths:
  - src/**/*.rs
tier: fast
---

Static regex or constant initialization guarded by `LazyLock` with a descriptive `.expect("...")` is an acceptable exception.
