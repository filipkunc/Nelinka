//! Shared visual order for painting and editor picking. Never rearranges physics data.
use crate::{
    document::{Level, Material},
    objects::ObjectKind,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawItem {
    Surface(usize),
    Grass(usize),
    Object(usize),
    Treat(usize),
}
impl DrawItem {
    pub fn id(self, level: &Level) -> u32 {
        match self {
            Self::Surface(i) | Self::Grass(i) => level.surfaces[i].id,
            Self::Object(i) => level.objects[i].id,
            Self::Treat(i) => level.treats[i].id,
        }
    }
    fn pass(self, level: &Level) -> u8 {
        match self {
            Self::Surface(_) => 0,
            Self::Grass(_) => 1,
            Self::Object(i)
                if matches!(
                    level.objects[i].kind,
                    ObjectKind::Water | ObjectKind::Waterfall
                ) =>
            {
                3
            }
            Self::Object(_) => 2,
            Self::Treat(_) => 4,
        }
    }
}
pub fn draw_order(level: &Level) -> Vec<DrawItem> {
    let mut items =
        Vec::with_capacity(level.surfaces.len() * 2 + level.objects.len() + level.treats.len());
    for (i, surface) in level.surfaces.iter().enumerate() {
        items.push(DrawItem::Surface(i));
        if surface.material == Material::Grass {
            items.push(DrawItem::Grass(i));
        }
    }
    items.extend((0..level.objects.len()).map(DrawItem::Object));
    items.extend((0..level.treats.len()).map(DrawItem::Treat));
    items.sort_by_key(|item| (level.layer(item.id(level)), item.pass(level)));
    items
}
