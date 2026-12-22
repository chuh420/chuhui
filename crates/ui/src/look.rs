use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShadowStyle {
    Soft,
    Hard { offset: f32, alpha: f32 },
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub speed: f64,
    pub overshoot: bool,
    pub steps: u32,
    pub cascade: bool,
    pub press: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            speed: 1.0,
            overshoot: true,
            steps: 0,
            cascade: true,
            press: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub corners: f32,
    pub corner_floor: f32,
    pub shadow: ShadowStyle,
    pub ripple: bool,
    pub motion: Motion,
    pub antialias: bool,
    pub pixel: u32,
    pub text_grid: f32,
    pub text_family: Option<&'static str>,
    pub slim: bool,
    pub chamfer: f32,
    pub uppercase: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            corners: 1.0,
            corner_floor: 4.0,
            shadow: ShadowStyle::Soft,
            ripple: true,
            motion: Motion::default(),
            antialias: true,
            pixel: 1,
            text_grid: 0.0,
            text_family: None,
            slim: false,
            chamfer: 0.0,
            uppercase: false,
        }
    }
}

thread_local! {
    static LOOK: Cell<Look> = Cell::new(Look::default());
}

pub fn look() -> Look {
    LOOK.with(Cell::get)
}

pub fn set_look(look: Look) {
    let look = Look {
        corners: look.corners.clamp(0.0, 1.0),
        corner_floor: look.corner_floor.max(0.0),
        pixel: look.pixel.clamp(1, 8),
        motion: Motion {
            speed: if look.motion.speed > 0.0 {
                look.motion.speed
            } else {
                1.0
            },
            ..look.motion
        },
        ..look
    };
    LOOK.with(|cell| cell.set(look));
}

pub fn duration(value: f64) -> f64 {
    value * look().motion.speed
}

fn grid_family(look: &Look, family: &str) -> bool {
    look.text_family.is_none_or(|grid| grid == family)
}

pub fn text_size(size: f32, family: &str) -> f32 {
    let look = look();
    if look.text_grid <= 0.0 || size <= 0.0 || !grid_family(&look, family) {
        return size;
    }
    let grid = look.text_grid * look.pixel as f32 / crate::widgets::ui_scale().max(0.01);
    ((size / grid).round().max(1.0)) * grid
}

pub fn uppercase(family: &str) -> bool {
    let look = look();
    look.uppercase && grid_family(&look, family)
}

pub fn upper(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let mut upper = c.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(u), None) if u.len_utf8() == c.len_utf8() => Some(u),
                _ => Some(c),
            }
        })
        .collect()
}

pub fn single_weight(family: &str) -> bool {
    look().text_family.is_some_and(|grid| grid == family)
}

pub fn crisp_threshold(family: &str) -> u8 {
    let look = look();
    if look.text_family.is_some_and(|grid| grid == family) {
        96
    } else {
        40
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_look_changes_nothing() {
        set_look(Look::default());
        assert_eq!(duration(220.0), 220.0);
        assert_eq!(text_size(13.0, "any"), 13.0);
    }

    #[test]
    fn text_grid_snaps_to_whole_cells() {
        set_look(Look {
            pixel: 2,
            text_grid: 8.0,
            text_family: Some("pixel"),
            ..Look::default()
        });
        crate::widgets::set_ui_scale(2.0);
        assert_eq!(text_size(13.0, "pixel"), 16.0);
        assert_eq!(text_size(5.0, "pixel"), 8.0);
        assert_eq!(text_size(30.0, "pixel"), 32.0);
        assert_eq!(text_size(13.0, "icons"), 13.0);
        assert_eq!(crisp_threshold("pixel"), 96);
        assert_eq!(crisp_threshold("icons"), 40);
        crate::widgets::set_ui_scale(1.22);
        set_look(Look::default());
    }

    #[test]
    fn set_look_clamps_values() {
        set_look(Look {
            corners: 3.0,
            pixel: 0,
            motion: Motion {
                speed: 0.0,
                ..Motion::default()
            },
            ..Look::default()
        });
        let look = look();
        assert_eq!(look.corners, 1.0);
        assert_eq!(look.pixel, 1);
        assert_eq!(look.motion.speed, 1.0);
        set_look(Look::default());
    }
}
