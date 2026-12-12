//! Small CPU-side packing helpers. Neither batching path changes painter order.
use super::*;
use std::ops::Range;

#[derive(Default)]
pub(super) struct MeshStream {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub ranges: Vec<Option<Range<u32>>>,
}
impl MeshStream {
    pub fn push(&mut self, command: &Command) {
        if command.geometry.shared || command.water.is_some() || command.shader != Shader::Art {
            self.ranges.push(None);
            return;
        }
        let base = self.vertices.len() as u32;
        let start = self.indices.len() as u32;
        self.vertices.extend_from_slice(&command.geometry.vertices);
        self.indices.extend(
            command
                .geometry
                .indices
                .iter()
                .map(|&i| base + u32::from(i)),
        );
        self.ranges.push(Some(start..self.indices.len() as u32));
    }
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.ranges.clear();
    }
}

/// Merge only adjacent commands. Streamed meshes share one instance only when
/// every transform, UV, tint and deformation parameter is identical.
pub(super) fn batch_end(
    commands: &[Command],
    streams: &MeshStream,
    start: usize,
    end: usize,
) -> usize {
    let first = &commands[start];
    let streamed = streams.ranges[start].is_some();
    let mut cursor = start + 1;
    while cursor < end {
        let next = &commands[cursor];
        if next.water.is_some()
            || first.shader != next.shader
            || first.texture != next.texture
            || streamed != streams.ranges[cursor].is_some()
            || if streamed {
                bytemuck::bytes_of(&first.instance) != bytemuck::bytes_of(&next.instance)
            } else {
                first.geometry.key != next.geometry.key
            }
        {
            break;
        }
        cursor += 1;
    }
    cursor
}

/// Append-only shelves keep existing glyph UVs stable when new text or DPI sizes
/// appear. One replicated edge texel preserves the old clamp-to-edge filtering.
pub(super) struct GlyphShelf {
    size: u32,
    x: u32,
    y: u32,
    height: u32,
}
impl GlyphShelf {
    pub fn new(size: u32) -> Self {
        Self {
            size,
            x: 0,
            y: 0,
            height: 0,
        }
    }
    pub fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        let (w, h) = (width.checked_add(2)?, height.checked_add(2)?);
        if w > self.size || h > self.size {
            return None;
        }
        let (x, y, row_height) = if self.x + w > self.size {
            (0, self.y + self.height, 0)
        } else {
            (self.x, self.y, self.height)
        };
        if y + h > self.size {
            return None;
        }
        self.x = x + w;
        self.y = y;
        self.height = row_height.max(h);
        Some((x, y))
    }
}

pub(super) fn padded_rgba(width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    assert!(width > 0 && height > 0);
    assert_eq!(data.len(), (width * height * 4) as usize);
    let mut padded = Vec::with_capacity(((width + 2) * (height + 2) * 4) as usize);
    for y in 0..height + 2 {
        for x in 0..width + 2 {
            let source = ((y.saturating_sub(1).min(height - 1) * width
                + x.saturating_sub(1).min(width - 1))
                * 4) as usize;
            padded.extend_from_slice(&data[source..source + 4]);
        }
    }
    padded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(x: f32) -> Command {
        mesh_command(&Mesh {
            vertices: vec![
                Vertex::new(x, 0., 0., 0., 0., WHITE),
                Vertex::new(x + 8., 0., 0., 1., 0., WHITE),
                Vertex::new(x, 8., 0., 0., 1., Color::new(1., 1., 1., 0.)),
            ],
            indices: vec![0, 1, 2],
            texture: None,
        })
    }
    #[test]
    fn mesh_stream_preserves_order_indices_and_batch_boundaries() {
        let mut commands = vec![mesh(0.), mesh(2.), mesh(4.), mesh(6.), mesh(8.), mesh(10.)];
        commands[2].texture = 1;
        commands[3].water = Some([0.; 32]);
        commands[5].instance.origin = [1., 2.];
        let mut stream = MeshStream::default();
        for c in &commands {
            stream.push(c);
        }
        assert_eq!(batch_end(&commands, &stream, 0, 6), 2);
        assert_eq!(batch_end(&commands, &stream, 2, 6), 3);
        assert_eq!(batch_end(&commands, &stream, 4, 6), 5);
        assert!(stream.ranges[3].is_none());
        assert_eq!(&stream.indices[..6], &[0, 1, 2, 3, 4, 5]);
        for (i, command) in commands.iter().enumerate().filter(|(i, _)| *i != 3) {
            let range = stream.ranges[i].clone().unwrap();
            for (&index, &source) in stream.indices[range.start as usize..range.end as usize]
                .iter()
                .zip(&command.geometry.indices)
            {
                assert_eq!(
                    bytemuck::bytes_of(&stream.vertices[index as usize]),
                    bytemuck::bytes_of(&command.geometry.vertices[source as usize])
                );
            }
        }
        // A new target/thumbnail must never merge into the preceding target.
        assert_eq!(batch_end(&commands, &stream, 0, 1), 1);
    }
    #[test]
    fn affine_triangles_remain_instanced_and_deformation_does_not_merge_meshes() {
        let mut first = mesh(0.);
        for v in &mut Arc::make_mut(&mut first.geometry).vertices {
            v.color = WHITE.array();
        }
        let shared = mesh_command(&Mesh {
            vertices: first.geometry.vertices.clone(),
            indices: vec![0, 1, 2],
            texture: None,
        });
        let mut moved = shared.clone();
        moved.instance.origin = [100., 200.];
        let commands = [shared, moved];
        let mut stream = MeshStream::default();
        for c in &commands {
            stream.push(c);
        }
        assert!(stream.vertices.is_empty());
        assert_eq!(batch_end(&commands, &stream, 0, 2), 2);
        let a = mesh(0.);
        let mut b = mesh(1.);
        b.instance.bend = [1., 0., 0., 0.];
        let commands = [a, b];
        stream.clear();
        for c in &commands {
            stream.push(c);
        }
        assert_eq!(batch_end(&commands, &stream, 0, 2), 1);
    }
    #[test]
    fn glyph_shelves_do_not_overlap_or_move_after_overflow() {
        let mut shelf = GlyphShelf::new(16);
        assert_eq!(shelf.allocate(6, 4), Some((0, 0)));
        assert_eq!(shelf.allocate(6, 2), Some((8, 0)));
        assert_eq!(shelf.allocate(14, 8), Some((0, 6)));
        assert_eq!(shelf.allocate(1, 1), None);
        assert_eq!(shelf.allocate(17, 1), None);
    }
    #[test]
    fn atlas_gutters_replicate_edges_including_corners() {
        let rgba = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let padded = padded_rgba(2, 2, &rgba);
        for y in 0usize..4 {
            for x in 0usize..4 {
                let source = (y.saturating_sub(1).min(1) * 2 + x.saturating_sub(1).min(1)) * 4;
                let at = (y * 4 + x) * 4;
                assert_eq!(&padded[at..at + 4], &rgba[source..source + 4]);
            }
        }
    }
}
