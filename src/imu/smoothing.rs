#[allow(dead_code)]
pub trait Smoothing: Sized {
    fn smooth_with_alpha(new: Self, old: Self, alpha: f32) -> Self;
}

impl Smoothing for f32 {
    fn smooth_with_alpha(new: Self, old: Self, alpha: f32) -> Self {
        alpha * new + (1.0 - alpha) * old
    }
}

impl Smoothing for [f32; 3] {
    fn smooth_with_alpha(new: Self, old: Self, alpha: f32) -> Self {
        [
            f32::smooth_with_alpha(new[0], old[0], alpha),
            f32::smooth_with_alpha(new[1], old[0], alpha),
            f32::smooth_with_alpha(new[2], old[0], alpha),
        ]
    }
}

// impl Smoothing for ImuData {
//     fn smooth_with_alpha(new: Self, old: Self, alpha: f32) -> Self {
//         Self {
//             acc: <[f32; 3]>::smooth_with_alpha(new.acc, old.acc, alpha),
//             gyro: <[f32; 3]>::smooth_with_alpha(new.gyro, old.gyro, alpha),
//             temp: f32::smooth_with_alpha(new.temp, old.temp, alpha),
//             timestamp: new.timestamp,
//             game_rotation: todo!(),
//             gravity: todo!(),
//         }
//     }
// }
