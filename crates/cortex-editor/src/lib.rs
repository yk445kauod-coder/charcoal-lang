//! Pure editor core for Cortex.
//!
//! No window, input, network or filesystem code lives here. The crate turns a
//! text buffer, cursors and theme tokens into a [`Frame`] that a shell can
//! render with `cortex-graphics`, which keeps every editor decision testable
//! without a display.

#![forbid(unsafe_code)]

pub mod buffer;
pub mod cursor;
pub mod highlight;
pub mod undo;
pub mod view;

pub use buffer::Buffer;
pub use cursor::{Cursor, CursorSet};
pub use highlight::{HighlightSpan, Highlighter, TokenClass};
pub use undo::{Edit, UndoTree};
pub use view::{DrawOp, EditorView, Frame, Theme};
