//! A frame of egui's packed into plain bytes, for a page's WebGL to paint (`painter` in
//! `crates/moody-web/page/moody.js`): what a built-in's window on a page (moody-web) and the
//! whole window on one (moody-page) hand over.

use egui::{Context, FullOutput, ImageData, TextureId, epaint::Primitive};

/// A frame's meshes and textures. Every number is little-endian.
#[derive(Default)]
pub struct Packed {
    /// Per mesh: its clip (4 `f32`), its texture, vertex and index counts (3 `u32`), the
    /// vertices (x, y, u, v as `f32`, then rgba as 4 `u8`) and the indices (`u32`).
    pub meshes: Vec<u8>,
    /// How many meshes.
    pub count: u32,
    /// Per texture to set: its number, x, y, width, height and whether it is whole (6 `u32`),
    /// then its pixels.
    pub textures: Vec<u8>,
    /// The textures to free once the meshes are painted.
    pub freed: Vec<u32>,
}

impl Packed {
    /// Takes in what a frame drew, in place of the one before.
    pub fn pack(&mut self, ctx: &Context, output: &mut FullOutput) {
        let primitives = ctx.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
        self.textures.clear();
        for (id, delta) in output.textures_delta.set.iter().flat_map(|(id, deltas)| deltas.iter().map(move |d| (id, d))) {
            let ImageData::Color(image) = &delta.image;
            let [x, y] = delta.pos.unwrap_or([0, 0]);
            for n in [texture_id(*id), x as u32, y as u32, image.size[0] as u32, image.size[1] as u32, delta.pos.is_none() as u32]
            {
                self.textures.extend_from_slice(&n.to_le_bytes());
            }
            for c in &image.pixels {
                self.textures.extend_from_slice(&c.to_array());
            }
        }
        self.freed = output.textures_delta.free.iter().map(|id| texture_id(*id)).collect();
        // Handed to the page above; egui asks that it be said.
        output.textures_delta.clear();
        self.meshes.clear();
        self.count = 0;
        for p in primitives {
            let Primitive::Mesh(mesh) = p.primitive else { continue };
            if mesh.indices.is_empty() {
                continue;
            }
            self.count += 1;
            let clip = p.clip_rect;
            for f in [clip.min.x, clip.min.y, clip.max.x, clip.max.y] {
                self.meshes.extend_from_slice(&f.to_le_bytes());
            }
            for n in [texture_id(mesh.texture_id), mesh.vertices.len() as u32, mesh.indices.len() as u32] {
                self.meshes.extend_from_slice(&n.to_le_bytes());
            }
            for v in &mesh.vertices {
                for f in [v.pos.x, v.pos.y, v.uv.x, v.uv.y] {
                    self.meshes.extend_from_slice(&f.to_le_bytes());
                }
                self.meshes.extend_from_slice(&v.color.to_array());
            }
            for i in &mesh.indices {
                self.meshes.extend_from_slice(&i.to_le_bytes());
            }
        }
    }
}

/// A texture's number for the page: egui's own (`Managed`) as they are; a page has no others.
fn texture_id(id: TextureId) -> u32 {
    match id {
        TextureId::Managed(n) => n as u32,
        TextureId::User(n) => n as u32 | 0x8000_0000,
    }
}
