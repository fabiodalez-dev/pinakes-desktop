//! DejaVu covers Arabic and Latin. Use an installed Chinese font for Han
//! characters and punctuation, on demand, without shipping a platform font.
use super::{Font, Fonts, Point, Surface, TextDirection};
use fontdb::{Database, Family, Query};
use std::sync::OnceLock;
use unicode_bidi::ParagraphBidiInfo;

pub(super) fn chinese(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{303f}' | '\u{3400}'..='\u{9fff}' |
        '\u{f900}'..='\u{faff}' | '\u{ff01}'..='\u{ff60}' | '\u{20000}'..='\u{323af}')
}

fn fallback() -> Option<&'static Font> {
    static FONT: OnceLock<Option<Font>> = OnceLock::new();
    FONT.get_or_init(|| {
        let mut db = Database::new();
        db.load_system_fonts();
        [
            "PingFang SC",
            "Heiti SC",
            "Songti SC",
            "Microsoft YaHei",
            "SimSun",
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "Source Han Sans SC",
            "WenQuanYi Zen Hei",
            "Noto Sans CJK JP",
        ]
        .iter()
        .find_map(|name| {
            let id = db.query(&Query {
                families: &[Family::Name(name)],
                ..Default::default()
            })?;
            db.with_face_data(id, |bytes, index| {
                let face = ttf_parser::Face::parse(bytes, index).ok()?;
                face.glyph_index('书')?;
                if face.permissions() == Some(ttf_parser::Permissions::Restricted)
                    || !face.is_subsetting_allowed()
                {
                    return None;
                }
                Font::new(bytes.to_vec().into(), index)
            })?
        })
    })
    .as_ref()
}

impl Fonts {
    pub(crate) fn draw(&self, s: &mut Surface, mut at: Point, bold: bool, size: f32, text: &str) {
        if text.is_empty() {
            return;
        }
        let base = if bold { &self.1 } else { &self.0 };
        if text.is_ascii() {
            s.draw_text(
                at,
                base.clone(),
                size,
                text,
                false,
                TextDirection::LeftToRight,
            );
            return;
        }
        // Keep digits, ISBNs and Latin names in reading order on an Arabic line.
        let info = ParagraphBidiInfo::new(text, None);
        let (levels, runs) = info.visual_runs(0..text.len());
        for run in runs {
            let rtl = levels[run.start].is_rtl();
            let dir = if rtl {
                TextDirection::RightToLeft
            } else {
                TextDirection::LeftToRight
            };
            let mut left = &text[run];
            while !left.is_empty() {
                let han = chinese(left.chars().next().unwrap());
                let end = left.find(|c| chinese(c) != han).unwrap_or(left.len());
                let (part, rest) = left.split_at(end);
                let font = if han {
                    fallback().unwrap_or(base)
                } else {
                    base
                };
                s.draw_text(at, font.clone(), size, part, false, dir);
                at.x += self.width(part, bold, size);
                left = rest;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_scripts_wrap_and_print() {
        let f = Fonts::new().unwrap();
        assert_eq!(f.wrap("个人图书馆", false, 10., 30.), ["个人图", "书馆"]);
        let pdf = super::super::paper(&[vec![(
            "الكتاب ISBN 9780441172719 个人图书馆".into(),
            false,
            12.,
            0.,
        )]])
        .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        #[cfg(target_os = "macos")]
        assert!(fallback().is_some());
    }
}
