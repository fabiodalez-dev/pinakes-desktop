//! What a recording says of itself: title, who reads, how long it lasts, its chapters.
use crate::{ebook::Info, Res};
use std::path::Path;

pub fn info(_path: &Path, _kind: &str) -> Res<Info> { Ok(Info::default()) }
