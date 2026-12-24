//! A markdown-flavored spec editor view for [gpui](https://www.gpui.rs/).
//!
//! [`SpecView`] is a multi-line editor that styles markdown as you type, with a
//! submit button and inline error text. Call [`bind_keys`] once at startup, then
//! create the view as an entity:
//!
//! ```no_run
//! use gpui::{App, AppContext, Entity};
//! use spec_view::SpecView;
//!
//! fn build(cx: &mut App) -> Entity<SpecView> {
//!     spec_view::bind_keys(cx);
//!     cx.new(|cx| {
//!         SpecView::new(cx)
//!             .with_placeholder("Describe the change…", cx)
//!             .with_submit_label("Create")
//!             .on_submit(|spec, window, _cx| {
//!                 println!("{spec}");
//!                 window.remove_window();
//!                 Ok(())
//!             })
//!     })
//! }
//! ```

mod editor;
pub mod markdown;
mod text_edit;
mod theme;
mod view;

pub use view::{SpecView, Submit, bind_keys};
