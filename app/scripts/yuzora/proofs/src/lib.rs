//! Kani proofs for the pure parts of Yuzora's crates (see Cargo.toml).
//!
//! Each proven file comes in at the crate root with #[path], so its own paths
//! resolve from here (an inline module would look in a folder that isn't there):
//!
//!   #[path = "../../../../crates/yuzora-perf/src/tree.rs"]
//!   mod perf_tree;
//!
//! and its harnesses sit in a module of their own under #[cfg(kani)], one
//! #[kani::proof] per invariant. An ordinary build compiles only the sources.

#![allow(dead_code)]
