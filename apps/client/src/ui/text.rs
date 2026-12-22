//! Shapes text and rasterises glyphs and pictograms into one coverage atlas.
//! Works in physical pixels and knows nothing about layout or the GPU.
use super::icons::Icon;
use crate::lang;
use icu_segmenter::{LineSegmenter, LineSegmenterBorrowed};
use std::{collections::HashMap, rc::Rc};
use swash::{
    FontRef, GlyphId,
    scale::{Render, ScaleContext, Source},
    shape::ShapeContext,
    zeno::{Fill, Format, Mask, Transform, Vector},
};

/// Weights of Google Sans.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Face {
    /// Labels and running text.
    Label,
    /// Figures and emphasis.
    Strong,
    /// Names, titles and buttons.
    Title,
}

impl Face {
    /// The variable font's weight, and its cut: 17 for text, 18 for display.
    fn axes(self) -> [(&'static str, f32); 2] {
        let (weight, cut) = match self {
            Face::Label => (500.0, 17.0),
            Face::Strong => (600.0, 17.0),
            Face::Title => (700.0, 18.0),
        };
        [("wght", weight), ("opsz", cut)]
    }
}

const FONT: &[u8] =
    include_bytes!("../../../../assets/runtime/fonts/GoogleSans[GRAD,opsz,wght].ttf");

pub const ATLAS_SIDE: u32 = 2048;
/// Glyphs are rasterised at this many horizontal fractions of a pixel.
const FRACTIONS: f32 = 4.0;
/// Shaped lines kept before the cache starts over.
const MAX_LINES: usize = 4096;

/// One shaped line: glyphs with their pen offsets, in pixels.
#[derive(Debug, Default)]
pub struct Line {
    pub glyphs: Vec<(GlyphId, f32)>,
    pub width: f32,
}

/// Where a glyph or pictogram sits in the atlas and relative to its origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub texel: [f32; 2],
    pub offset: [f32; 2],
    pub size: [f32; 2],
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum Key {
    Glyph(Face, GlyphId, u32, u8),
    Icon(Icon, u32),
}

/// Shelf-packed single-channel coverage.
pub struct Atlas {
    pub pixels: Vec<u8>,
    shelf: [u32; 3],
    /// Rows changed since the last upload.
    pub dirty: Option<(u32, u32)>,
    full: bool,
}

impl Atlas {
    fn new() -> Self {
        Self {
            pixels: vec![0; (ATLAS_SIDE * ATLAS_SIDE) as usize],
            shelf: [0; 3],
            dirty: Some((0, ATLAS_SIDE)),
            full: false,
        }
    }

    /// Copy one mask in, with a clear texel after it on both axes.
    fn insert(&mut self, width: u32, height: u32, mask: &[u8]) -> Option<[f32; 2]> {
        let [mut x, mut y, mut tall] = self.shelf;
        if x + width + 1 > ATLAS_SIDE {
            (x, y, tall) = (0, y + tall, 0);
        }
        if width + 1 > ATLAS_SIDE || y + height + 1 > ATLAS_SIDE {
            self.full = true;
            return None;
        }
        for (row, line) in mask.chunks_exact(width as usize).enumerate() {
            let at = ((y + row as u32) * ATLAS_SIDE + x) as usize;
            self.pixels[at..at + width as usize].copy_from_slice(line);
        }
        let (from, to) = self.dirty.unwrap_or((y, y));
        self.dirty = Some((from.min(y), to.max(y + height)));
        self.shelf = [x + width + 1, y, tall.max(height + 1)];
        Some([x as f32, y as f32])
    }
}

pub struct Text {
    font: FontRef<'static>,
    shape: ShapeContext,
    scale: ScaleContext,
    lines: HashMap<(Face, u32, u32), HashMap<String, Rc<Line>>>,
    segmenter: LineSegmenterBorrowed<'static>,
    breaks: HashMap<String, Rc<[usize]>>,
    sprites: HashMap<Key, Option<Sprite>>,
    pub atlas: Atlas,
}

impl Text {
    pub fn new() -> Self {
        Self {
            font: FontRef::from_index(FONT, 0).expect("bundled font"),
            shape: ShapeContext::new(),
            scale: ScaleContext::new(),
            lines: HashMap::new(),
            segmenter: LineSegmenter::new_dictionary(Default::default()),
            breaks: HashMap::new(),
            sprites: HashMap::new(),
            atlas: Atlas::new(),
        }
    }

    /// Between frames only: drawn shapes point into the atlas.
    pub fn trim(&mut self) {
        if self.atlas.full {
            self.atlas = Atlas::new();
            self.sprites.clear();
        }
        if self.lines.values().map(HashMap::len).sum::<usize>() > MAX_LINES {
            self.lines.clear();
        }
        if self.breaks.len() > MAX_LINES {
            self.breaks.clear();
        }
    }

    /// Where a line of `text` may end, as byte offsets, with its end. Thai has
    /// no spaces between words, so a dictionary finds them.
    pub fn breaks(&mut self, text: &str) -> Rc<[usize]> {
        if let Some(known) = self.breaks.get(text) {
            return known.clone();
        }
        let bytes = text.as_bytes();
        let mut at: Vec<usize> = self.segmenter.segment_str(text).skip(1).collect();
        // A figure stays with the unit after it, as in `3 เดือน`.
        at.retain(|&i| {
            let unit = i < bytes.len() && !bytes[i].is_ascii();
            !(unit && i > 1 && bytes[i - 1] == b' ' && bytes[i - 2].is_ascii_digit())
        });
        for word in lang::together() {
            for (from, _) in text.match_indices(word.as_str()) {
                at.retain(|&i| i <= from || i >= from + word.len());
            }
        }
        let at: Rc<[usize]> = at.into();
        self.breaks.insert(text.to_owned(), at.clone());
        at
    }

    /// `tracking` is extra pixels after each glyph. Figures share one width.
    pub fn line(&mut self, face: Face, size: f32, tracking: f32, text: &str) -> Rc<Line> {
        let cache = self
            .lines
            .entry((face, size.to_bits(), tracking.to_bits()))
            .or_default();
        if let Some(line) = cache.get(text) {
            return line.clone();
        }
        let mut shaper = self
            .shape
            .builder(self.font)
            .size(size)
            .variations(face.axes())
            .features([("tnum", 1)])
            .build();
        shaper.add_str(text);
        let mut line = Line::default();
        shaper.shape_with(|cluster| {
            for g in cluster.glyphs {
                line.glyphs.push((g.id, line.width + g.x));
                line.width += g.advance;
            }
            line.width += tracking;
        });
        // No space after the last glyph, so centred text stays centred.
        line.width = (line.width - tracking).max(0.0);
        let line = Rc::new(line);
        cache.insert(text.to_owned(), line.clone());
        line
    }

    /// The glyph drawn with its pen at `x`, and the whole pixel to draw it from.
    pub fn glyph(&mut self, face: Face, id: GlyphId, size: f32, x: f32) -> Option<(Sprite, f32)> {
        let steps = (x * FRACTIONS).round();
        let (whole, part) = (
            (steps / FRACTIONS).floor(),
            steps.rem_euclid(FRACTIONS) as u8,
        );
        let key = Key::Glyph(face, id, size.to_bits(), part);
        let sprite = *self.sprites.entry(key).or_insert_with(|| {
            let mut scaler = self
                .scale
                .builder(self.font)
                .size(size)
                .variations(face.axes())
                .build();
            let image = Render::new(&[Source::Outline])
                .format(Format::Alpha)
                .offset(Vector::new(f32::from(part) / FRACTIONS, 0.0))
                .render(&mut scaler, id)?;
            let p = image.placement;
            if p.width == 0 || p.height == 0 {
                return None;
            }
            Some(Sprite {
                texel: self.atlas.insert(p.width, p.height, &image.data)?,
                offset: [p.left as f32, -p.top as f32],
                size: [p.width as f32, p.height as f32],
            })
        });
        sprite.map(|s| (s, whole))
    }

    /// A pictogram `side` pixels wide, offset from its top-left corner.
    pub fn icon(&mut self, icon: Icon, side: f32) -> Option<Sprite> {
        let side = side.round().max(1.0);
        let key = Key::Icon(icon, side as u32);
        *self.sprites.entry(key).or_insert_with(|| {
            let (mask, p) = Mask::new(icon.path())
                .style(Fill::EvenOdd)
                .transform(Some(Transform::scale(side / 24.0, side / 24.0)))
                .render();
            Some(Sprite {
                texel: self.atlas.insert(p.width, p.height, &mask)?,
                offset: [p.left as f32, p.top as f32],
                size: [p.width as f32, p.height as f32],
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_share_a_width_and_tracking_spreads_a_line() {
        let mut t = Text::new();
        for face in [Face::Label, Face::Strong, Face::Label] {
            let ones = t.line(face, 16.0, 0.0, "11,111").width;
            assert!((ones - t.line(face, 16.0, 0.0, "88,888").width).abs() < 0.01);
        }
        let plain = t.line(Face::Label, 12.0, 0.0, "Road").width;
        let wide = t.line(Face::Label, 12.0, 2.0, "Road").width;
        assert!(
            (wide - plain - 6.0).abs() < 0.01,
            "three gaps in four letters"
        );
        assert_eq!(t.line(Face::Label, 12.0, 0.0, "").width, 0.0);
    }

    #[test]
    fn every_character_the_interface_prints_has_a_glyph() {
        let t = Text::new();
        let words = lang::Lang::ALL.map(|l| l.source()).concat();
        let shown = ('!'..='~').chain("−–×·%…≥’".chars()).chain(words.chars());
        for c in shown.filter(|c| *c != '\n') {
            assert_ne!(t.font.charmap().map(c), 0, "no glyph for {c}");
        }
    }

    #[test]
    fn thai_lines_end_between_words() {
        let mut t = Text::new();
        let mut words = |text: &str| -> Vec<String> {
            let mut from = 0;
            let ends = t.breaks(text);
            let cut = |&to: &usize| text[std::mem::replace(&mut from, to)..to].trim().to_owned();
            ends.iter().map(cut).collect()
        };
        assert_eq!(words("Roads, 3 days"), ["Roads,", "3", "days"]);
        assert_eq!(words(""), [""; 0]);
        lang::with(lang::Lang::Thai, || {
            let text = "โรงพยาบาลดูแลคนได้มากกว่าคลินิก";
            let cut = words(text);
            assert_eq!(cut, ["โรงพยาบาล", "ดูแล", "คน", "ได้", "มากกว่า", "คลินิก"]);
            assert_eq!(words("ภายใน 3 เดือน"), ["ภายใน", "3 เดือน"]);
        });
    }

    #[test]
    fn sprites_are_cached_and_never_overlap() {
        let mut t = Text::new();
        let mut boxes = Vec::new();
        for icon in Icon::ALL {
            let s = t.icon(icon, 20.0).expect("fits");
            assert_eq!(t.icon(icon, 20.0), Some(s));
            // Filled inside its own square.
            let inside = |k: usize| s.offset[k] >= -1.0 && s.offset[k] + s.size[k] <= 21.0;
            assert!(inside(0) && inside(1), "{icon:?} {s:?}");
            boxes.push(s);
        }
        let line = t.line(Face::Title, 23.0, 0.0, "Statecraft");
        for &(id, x) in &line.glyphs {
            boxes.extend(t.glyph(Face::Title, id, 23.0, x).map(|(s, _)| s));
        }
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[..i] {
                let apart = |k: usize| {
                    a.texel[k] + a.size[k] < b.texel[k] + 0.5
                        || b.texel[k] + b.size[k] < a.texel[k] + 0.5
                };
                assert!(a.texel == b.texel || apart(0) || apart(1), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_full_atlas_starts_over_between_frames() {
        let mut t = Text::new();
        let mut size = 200.0;
        while !t.atlas.full {
            t.icon(Icon::Clinic, size);
            size += 1.0;
        }
        assert!(t.icon(Icon::Road, 180.0).is_none());
        t.trim();
        assert!(t.icon(Icon::Road, 180.0).is_some());
        assert_eq!(t.atlas.dirty, Some((0, ATLAS_SIDE)));
    }
}
