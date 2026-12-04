//! # `tui`
//!
//! Terminal file manager built with [`ratatui`] and the shared
//! [`ratatui-ui`] design system. Follows Clean Architecture:
//! `domain` (pure models/operations) → `application` (use cases + ports) →
//! `adapters` (filesystem/preview/system) → `presentation` (TUI).
//!
//! [`ratatui`]: https://docs.rs/ratatui

pub mod adapters;
pub mod application;
pub mod domain;
pub mod presentation;
pub mod shared;
