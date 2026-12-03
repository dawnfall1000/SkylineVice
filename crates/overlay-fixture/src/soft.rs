//! A small CPU rasteriser for the overlay's `DrawData`: scissored, indexed, vertex-coloured
//! triangles sampled from RGBA8 textures with premultiplied alpha blending. It exists so the
//! fixture can write screenshots of the Controls page without a GPU or a window.

use std::collections::HashMap;
use std::path::Path;

use sv_quality::overlay::renderer::DrawData;

pub struct Canvas {
    pub width: u32,
    pub height: u32,
    /// RGBA8, row-major.
    pub pixels: Vec<u8>,
    textures: HashMap<u64, Texture>,
}

#[derive(Clone)]
struct Texture {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    /// A dark vertical gradient standing in for the title's frame.
    pub fn new(width: u32, height: u32) -> Self {
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        for y in 0..height {
            let t = y as f32 / height as f32;
            let (r, g, b) = (
                (28.0 + 40.0 * t) as u8,
                (52.0 + 36.0 * (1.0 - t)) as u8,
                (88.0 + 30.0 * (1.0 - t)) as u8,
            );
            for x in 0..width {
                let i = ((y * width + x) * 4) as usize;
                pixels[i..i + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
        Self {
            width,
            height,
            pixels,
            textures: HashMap::new(),
        }
    }

    /// A fresh frame that shares `other`'s textures (the font atlas is uploaded only when it
    /// changes, so a screenshot of a later frame needs the textures of earlier ones).
    pub fn with_textures_of(mut self, other: &Self) -> Self {
        self.textures = other.textures.clone();
        self
    }

    /// Apply texture patches, then draw every call.
    pub fn draw(&mut self, data: &DrawData) {
        self.upload(data);
        self.paint(data);
    }

    /// Texture patches only; call for every frame so the atlas stays current.
    pub fn upload(&mut self, data: &DrawData) {
        for u in &data.texture_updates {
            let t = self.textures.entry(u.id).or_insert_with(|| Texture {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            });
            if u.whole {
                t.width = u.width;
                t.height = u.height;
                t.pixels = u.pixels.clone();
            } else {
                for row in 0..u.height {
                    let dst = (((u.y + row) * t.width + u.x) * 4) as usize;
                    let src = (row * u.width * 4) as usize;
                    let len = (u.width * 4) as usize;
                    if dst + len <= t.pixels.len() {
                        t.pixels[dst..dst + len].copy_from_slice(&u.pixels[src..src + len]);
                    }
                }
            }
        }
    }

    pub fn paint(&mut self, data: &DrawData) {
        for call in &data.calls {
            let Some(tex) = self.textures.get(&call.texture_id) else {
                continue;
            };
            let [cx, cy, cw, ch] = call.clip;
            let first = call.index_offset as usize;
            let tris = &data.indices[first..first + call.index_count as usize];
            for tri in tris.chunks_exact(3) {
                let v = |i: u32| &data.vertices[(call.vertex_offset + i as i32) as usize];
                let (a, b, c) = (v(tri[0]), v(tri[1]), v(tri[2]));
                raster(
                    &mut self.pixels,
                    self.width,
                    self.height,
                    [cx, cy, cx + cw, cy + ch],
                    tex,
                    [a, b, c],
                );
            }
        }
    }

    pub fn save_png(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut enc = png::Encoder::new(file, self.width, self.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&self.pixels)?;
        Ok(())
    }

    /// Count of pixels that differ from `other` (same size), for "the page changed" checks.
    pub fn diff_pixels(&self, other: &Self) -> usize {
        self.pixels
            .chunks_exact(4)
            .zip(other.pixels.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count()
    }
}

fn raster(
    out: &mut [u8],
    width: u32,
    height: u32,
    clip: [u32; 4],
    tex: &Texture,
    tri: [&sv_quality::overlay::renderer::Vertex; 3],
) {
    let [a, b, c] = tri;
    let area = edge(a.pos, b.pos, c.pos);
    if area.abs() < 1e-6 {
        return;
    }
    let min_x = a.pos[0]
        .min(b.pos[0])
        .min(c.pos[0])
        .floor()
        .max(clip[0] as f32) as u32;
    let min_y = a.pos[1]
        .min(b.pos[1])
        .min(c.pos[1])
        .floor()
        .max(clip[1] as f32) as u32;
    let max_x = (a.pos[0].max(b.pos[0]).max(c.pos[0]).ceil() as u32)
        .min(clip[2])
        .min(width);
    let max_y = (a.pos[1].max(b.pos[1]).max(c.pos[1]).ceil() as u32)
        .min(clip[3])
        .min(height);
    let col = |v: &sv_quality::overlay::renderer::Vertex| {
        let [r, g, b, al] = v.color.to_le_bytes();
        [f32::from(r), f32::from(g), f32::from(b), f32::from(al)]
    };
    let (ca, cb, cc) = (col(a), col(b), col(c));
    for y in min_y..max_y {
        for x in min_x..max_x {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let w0 = edge(b.pos, c.pos, p) / area;
            let w1 = edge(c.pos, a.pos, p) / area;
            let w2 = edge(a.pos, b.pos, p) / area;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let u = w0 * a.uv[0] + w1 * b.uv[0] + w2 * c.uv[0];
            let v = w0 * a.uv[1] + w1 * b.uv[1] + w2 * c.uv[1];
            let t = sample(tex, u, v);
            let mut src = [0.0f32; 4];
            for k in 0..4 {
                let vc = w0 * ca[k] + w1 * cb[k] + w2 * cc[k];
                src[k] = vc * t[k] / 255.0;
            }
            let i = ((y * width + x) * 4) as usize;
            let inv = 1.0 - src[3] / 255.0;
            for k in 0..3 {
                out[i + k] = (src[k] + f32::from(out[i + k]) * inv)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            out[i + 3] = 255;
        }
    }
}

fn edge(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// Bilinear sample, clamped.
fn sample(tex: &Texture, u: f32, v: f32) -> [f32; 4] {
    if tex.width == 0 || tex.height == 0 {
        return [255.0; 4];
    }
    let fx = (u * tex.width as f32 - 0.5).clamp(0.0, tex.width as f32 - 1.0);
    let fy = (v * tex.height as f32 - 0.5).clamp(0.0, tex.height as f32 - 1.0);
    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(tex.width - 1), (y0 + 1).min(tex.height - 1));
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let px =
        |x: u32, y: u32, k: usize| f32::from(tex.pixels[((y * tex.width + x) * 4) as usize + k]);
    let mut out = [0.0; 4];
    for (k, slot) in out.iter_mut().enumerate() {
        let top = px(x0, y0, k) * (1.0 - tx) + px(x1, y0, k) * tx;
        let bottom = px(x0, y1, k) * (1.0 - tx) + px(x1, y1, k) * tx;
        *slot = top * (1.0 - ty) + bottom * ty;
    }
    out
}
