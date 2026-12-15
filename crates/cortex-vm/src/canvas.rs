#[derive(Clone, Debug, Default)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        let length = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        Self {
            width,
            height,
            pixels: vec![0; length],
        }
    }

    pub fn index(&self, x: i64, y: i64) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return None;
        }
        Some(((y as usize) * (self.width as usize) + (x as usize)) * 4)
    }

    pub fn set(&mut self, x: i64, y: i64, color: [u8; 4]) {
        if let Some(index) = self.index(x, y) {
            self.pixels[index..index + 4].copy_from_slice(&color);
        }
    }

    pub fn get(&self, x: i64, y: i64) -> Option<[u8; 4]> {
        self.index(x, y).map(|index| {
            [
                self.pixels[index],
                self.pixels[index + 1],
                self.pixels[index + 2],
                self.pixels[index + 3],
            ]
        })
    }
}
