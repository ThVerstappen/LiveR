#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pause {
    pub manual: bool,
    pub fullscreen: bool,
    pub listed_game: bool,
    pub target_lost: bool,
}

impl Pause {
    pub fn paused(&self) -> bool {
        self.manual || self.fullscreen || self.listed_game || self.target_lost
    }
}

pub fn crop(src: [u32; 2], dst: [u32; 2]) -> Option<[f32; 4]> {
    if src.contains(&0) || dst.contains(&0) {
        return None;
    }

    let src_aspect = f64::from(src[0]) / f64::from(src[1]);
    let dst_aspect = f64::from(dst[0]) / f64::from(dst[1]);

    if src_aspect > dst_aspect {
        let width = dst_aspect / src_aspect;
        Some([((1.0 - width) / 2.0) as f32, 0.0, width as f32, 1.0])
    } else {
        let height = src_aspect / dst_aspect;
        Some([0.0, ((1.0 - height) / 2.0) as f32, 1.0, height as f32])
    }
}
