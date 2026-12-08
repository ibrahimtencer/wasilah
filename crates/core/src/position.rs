#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Pixels(f64),
    Percent(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy)]
enum Origin {
    Start,
    Center,
    End,
}

pub fn parse_length(text: &str) -> Option<Length> {
    //reads a CSS length in pixels or percent; a bare number counts as pixels
    let text = text.trim();
    let number = |digits: &str| digits.trim().parse::<f64>().ok().filter(|value| value.is_finite());
    match text.strip_suffix('%') {
        Some(digits) => number(digits).map(Length::Percent),
        None => number(text.strip_suffix("px").unwrap_or(text)).map(Length::Pixels),
    }
}

fn along(origin: Origin, length: Length, free: i32) -> i32 {
    let amount = match length {
        Length::Pixels(pixels) => pixels,
        Length::Percent(percent) => f64::from(free) * percent / 100.0,
    };
    let offset = match origin {
        Origin::Start => amount,
        Origin::Center => f64::from(free) / 2.0 + amount,
        Origin::End => f64::from(free) - amount,
    };
    (offset.round() as i32).clamp(0, free.max(0))
}

pub fn place(anchor: &str, x: Length, y: Length, monitor: Rect, window: (i32, i32)) -> (i32, i32) {
    //returns the window's top left corner, kept fully on the monitor
    let (horizontal, vertical) = match anchor {
        "right" | "top-right" => (Origin::End, Origin::Start),
        "bottom" | "bottom-left" => (Origin::Start, Origin::End),
        "bottom-right" => (Origin::End, Origin::End),
        "center" => (Origin::Center, Origin::Center),
        _ => (Origin::Start, Origin::Start),
    };
    (monitor.x + along(horizontal, x, monitor.width - window.0), monitor.y + along(vertical, y, monitor.height - window.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Rect = Rect { x: 1920, y: 0, width: 1000, height: 800 };
    const WINDOW: (i32, i32) = (600, 100);

    fn at(anchor: &str, x: &str, y: &str) -> (i32, i32) {
        place(anchor, parse_length(x).unwrap(), parse_length(y).unwrap(), MONITOR, WINDOW)
    }

    #[test]
    fn lengths() {
        assert_eq!(parse_length("120px"), Some(Length::Pixels(120.0)));
        assert_eq!(parse_length(" -10% "), Some(Length::Percent(-10.0)));
        assert_eq!(parse_length("7"), Some(Length::Pixels(7.0)));
        assert_eq!(parse_length("wide"), None);
        assert_eq!(parse_length("NaN"), None);
    }

    #[test]
    fn percent_is_of_the_free_space() {
        assert_eq!(at("", "50%", "50%"), (1920 + 200, 350));
        assert_eq!(at("top", "100%", "0%"), (1920 + 400, 0));
        assert_eq!(at("bottom-right", "0%", "0%"), (1920 + 400, 700));
        assert_eq!(at("bottom-right", "100%", "100%"), (1920, 0));
    }

    #[test]
    fn pixels_run_inward_from_the_anchor() {
        assert_eq!(at("top-left", "120px", "30px"), (1920 + 120, 30));
        assert_eq!(at("right", "20px", "30px"), (1920 + 380, 30));
        assert_eq!(at("bottom", "20px", "30px"), (1920 + 20, 670));
        assert_eq!(at("center", "-50px", "10px"), (1920 + 150, 360));
    }

    #[test]
    fn the_window_stays_on_the_monitor() {
        assert_eq!(at("", "5000px", "-40px"), (1920 + 400, 0));
        assert_eq!(at("center", "-90%", "200%"), (1920, 700));
        assert_eq!(place("", Length::Percent(50.0), Length::Percent(50.0), MONITOR, (1200, 900)), (1920, 0));
    }
}
