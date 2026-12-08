pub fn insets(radius: i32) -> Vec<i32> {
    //how far each of the top rows of a rounded corner starts from the side, in whole pixels
    (0..radius)
        .map(|row| {
            let rise = f64::from(radius) - f64::from(row) - 0.5;
            radius - (f64::from(radius * radius) - rise * rise).sqrt().round() as i32
        })
        .collect()
}

pub fn rows(width: i32, height: i32, radius: i32) -> Vec<(i32, i32, i32, i32)> {
    //the rectangles of a window with all four corners cut
    let insets = insets(radius.min(height / 2).min(width / 2));
    let corner = insets.len() as i32;
    let top = insets.iter().enumerate().map(|(row, inset)| (*inset, row as i32, width - 2 * inset, 1));
    let bottom = insets.iter().enumerate().map(|(row, inset)| (*inset, height - 1 - row as i32, width - 2 * inset, 1));
    top.chain([(0, corner, width, height - 2 * corner)]).chain(bottom).collect()
}

pub fn outline(width: i32, height: i32, radius: i32) -> Vec<(i32, i32, i32, i32)> {
    //the pixels just inside the cut shape, as a solid stepped line of rectangles
    let insets = insets(radius.min(height / 2).min(width / 2));
    let corner = insets.len() as i32;
    let steps = insets.iter().enumerate().flat_map(|(row, inset)| {
        let run = if row == 0 { width - 2 * inset } else { (insets[row - 1] - inset).max(1) };
        let y = row as i32;
        [(*inset, y, run, 1), (width - inset - run, y, run, 1), (*inset, height - 1 - y, run, 1), (width - inset - run, height - 1 - y, run, 1)]
    });
    steps.chain([(0, corner, 1, height - 2 * corner), (width - 1, corner, 1, height - 2 * corner)]).filter(|(_, _, run, tall)| *run > 0 && *tall > 0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_symmetric_and_steps_touch() {
        let insets = insets(12);
        assert_eq!((insets.len(), insets[11]), (12, 0));
        assert!(insets.windows(2).all(|pair| pair[0] >= pair[1]) && insets[0] > 3);
        let shape = rows(100, 60, 12);
        assert_eq!(shape.iter().map(|(_, _, _, tall)| tall).sum::<i32>(), 60);
        assert!(shape.iter().all(|(x, _, wide, _)| 2 * x + wide == 100));
    }

    #[test]
    fn the_outline_stays_inside_the_shape_and_has_no_gaps() {
        let inside = |x: i32, y: i32| rows(100, 60, 12).iter().any(|(left, top, wide, tall)| x >= *left && x < left + wide && y >= *top && y < top + tall);
        let lined = |x: i32, y: i32| outline(100, 60, 12).iter().any(|(left, top, wide, tall)| x >= *left && x < left + wide && y >= *top && y < top + tall);
        let edge = |x: i32, y: i32| inside(x, y) && [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].iter().any(|(nx, ny)| !inside(*nx, *ny));
        assert!((0..100).all(|x| (0..60).all(|y| !lined(x, y) || inside(x, y))));
        assert!((0..100).all(|x| (0..60).all(|y| !edge(x, y) || lined(x, y))));
    }
}
