//! A response curve with more teeth than it has points, such as the Comb
//! Filter's: sampled column by column, so no tooth is missed and none is
//! invented (module-faces.md, A curve with many teeth).

/// Columns across the axis: about one for each world unit of a face 13 grid
/// units wide, so at 100% zoom a column is about a pixel wide.
pub(super) const COLUMNS: usize = 240;

/// A curve's line, and the span behind it: a point at the highest level in
/// each column, and each column's sides with its lowest and highest level.
///
/// `turns` are the places of every peak and floor, left to right, from 0 to
/// 1, and `height` is the curve's height at a place. The curve only rises or
/// only falls between two turns, so its extremes in a column are at the
/// column's sides or at a turn inside it. A point stands at its true place,
/// so a peak in the line is a peak of the curve.
pub(super) fn columns(turns: &[f32], height: impl Fn(f32) -> f32) -> (Vec<[f32; 2]>, Vec<[f32; 4]>) {
    let at = |x: f32| [x, height(x)];
    let mut left = at(0.0);
    let mut points = vec![left];
    let mut spans = Vec::with_capacity(COLUMNS);
    let mut turns = turns.iter().copied().peekable();
    // Whether the last column so far has a turn in it.
    let mut crowded = false;
    for column in 1..=COLUMNS {
        let right = at(column as f32 / COLUMNS as f32);
        let (mut highest, mut lowest) = (left, left[1]);
        let mut take = |point: [f32; 2]| {
            if point[1] > highest[1] {
                highest = point;
            }
            lowest = lowest.min(point[1]);
        };
        crowded = false;
        while let Some(turn) = turns.next_if(|&turn| turn <= right[0]) {
            crowded = true;
            take(at(turn));
        }
        take(right);
        if points.last().is_none_or(|last| last[0] < highest[0]) {
            points.push(highest);
        }
        spans.push([left[0], right[0], lowest, highest[1]]);
        left = right;
    }
    // The line ends at the plot's edge: at the curve's own height there, but
    // where the last column has teeth, at the highest of them. The edge itself
    // can be a floor, which would draw a hook at the end of a level top.
    if let Some(&[x, highest]) = points.last()
        && x < 1.0
    {
        points.push([1.0, if crowded { highest } else { left[1] }]);
    }
    (points, spans)
}

#[cfg(test)]
mod tests;
