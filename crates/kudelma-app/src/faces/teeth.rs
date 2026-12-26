//! A response curve with more teeth than it has points, such as the Comb
//! Filter's: every tooth at its true place where there is room to draw it,
//! and the line of the peaks over a fill where there is not (module-faces.md,
//! A curve with many teeth).

/// Columns across the axis: about one for each world unit of a face 13 grid
/// units wide, so at 100% zoom a column is about a pixel wide.
pub(super) const COLUMNS: usize = 240;

/// The fewest columns from one peak to the next that hold a tooth: a peak,
/// two flanks, and a floor.
const TOOTH: usize = 4;

/// The place of the side of a column, from 0 to 1.
fn side(column: usize) -> f32 {
    column as f32 / COLUMNS as f32
}

/// A curve's line, and the fill under it where its teeth crowd.
///
/// `turns` are the places of every peak and floor by turns, left to right,
/// from 0 to 1, with the next ones past 1, so the last tooth's width is known
/// before its next peak comes onto the axis, and `height` is the curve's
/// height at a place. While each tooth has room, the line goes through every
/// peak and floor. From the last peak whose tooth has room on, it joins the
/// peaks, and the fill reaches from the line of the floors up to it.
pub(super) fn teeth(turns: &[f32], height: impl Fn(f32) -> f32) -> (Vec<[f32; 2]>, Vec<[f32; 4]>) {
    let at = |x: f32| [x, height(x)];
    let turns: Vec<[f32; 2]> = turns.iter().map(|&x| at(x)).collect();
    let [peaks, floors] = peaks_and_floors(&turns, height(0.0));
    let crowd = peaks
        .windows(2)
        .position(|pair| pair[0][0] <= 1.0 && pair[1][0] - pair[0][0] < side(TOOTH));
    let end = crowd.map_or(1.0, |last| peaks[last][0]);

    let mut points = open(&turns, end, at);
    let Some(last) = crowd else {
        return (points, Vec::new());
    };
    join(&mut points, &peaks[last + 1..]);
    let fill = fill(&points, &floors, end);
    (points, fill)
}

/// The line of [`teeth`] alone, for a live curve, which has no fill: with a
/// peak in every [`TOOTH`] columns where the teeth crowd, and the height
/// worked out only for the points it keeps. So its cost does not grow with
/// the teeth.
pub(super) fn tops(turns: &[f32], height: impl Fn(f32) -> f32) -> Vec<[f32; 2]> {
    let at = |x: f32| [x, height(x)];
    // Which of the turns are peaks shows on the first two.
    let first: Vec<[f32; 2]> = turns.iter().take(2).map(|&x| at(x)).collect();
    let [peaks, _] = peaks_and_floors(&first, height(0.0));
    let skip = usize::from(peaks.first() != first.first());
    let peaks: Vec<f32> = turns.iter().copied().skip(skip).step_by(2).collect();
    let crowd = peaks
        .windows(2)
        .position(|pair| pair[0] <= 1.0 && pair[1] - pair[0] < side(TOOTH));
    let end = crowd.map_or(1.0, |last| peaks[last]);
    let roomy: Vec<[f32; 2]> = turns.iter().take_while(|&&x| x <= end).map(|&x| at(x)).collect();
    let mut points = open(&roomy, end, at);
    if let Some(last) = crowd {
        let mut kept = end;
        let far = |&x: &f32| {
            let keep = x > 1.0 || x - kept >= side(TOOTH);
            if keep {
                kept = x;
            }
            keep
        };
        let peaks: Vec<[f32; 2]> = peaks[last + 1..].iter().copied().filter(far).map(at).collect();
        join(&mut points, &peaks);
    }
    points
}

/// The peaks and the floors among `turns`, which come by turns, for a curve
/// that starts at the height `start`.
fn peaks_and_floors(turns: &[[f32; 2]], start: f32) -> [Vec<[f32; 2]>; 2] {
    let floor_first = match turns {
        [first, second, ..] => first[1] < second[1],
        [only] => only[1] < start,
        [] => false,
    };
    let from = |first: bool| turns.iter().skip(usize::from(first)).step_by(2).copied().collect();
    [from(floor_first), from(!floor_first)]
}

/// The line up to `end` where every tooth has room: through each column's
/// sides and each turn, left to right.
fn open(turns: &[[f32; 2]], end: f32, at: impl Fn(f32) -> [f32; 2]) -> Vec<[f32; 2]> {
    let mut turns = turns.iter().copied().take_while(|turn| turn[0] <= end).peekable();
    let mut points: Vec<[f32; 2]> = Vec::with_capacity(COLUMNS + 2);
    for x in (0..=COLUMNS).map(side).take_while(|&x| x <= end) {
        points.extend(std::iter::from_fn(|| turns.next_if(|turn| turn[0] < x)));
        points.push(at(x));
        // A turn on a column's side is that point already.
        turns.next_if(|turn| turn[0] == x);
    }
    points.extend(turns);
    points
}

/// Adds the line through crowded `peaks`, the highest in each column, on to
/// the right edge, so its points do not grow with the teeth.
fn join(points: &mut Vec<[f32; 2]>, peaks: &[[f32; 2]]) {
    let shown = peaks.partition_point(|peak| peak[0] <= 1.0);
    let mut last = None;
    for &peak in &peaks[..shown] {
        let column = (peak[0] * COLUMNS as f32) as usize;
        if last == Some(column) {
            if let Some(point) = points.last_mut().filter(|point| point[1] < peak[1]) {
                *point = peak;
            }
        } else {
            points.push(peak);
            last = Some(column);
        }
    }
    // The edge itself can be a floor, so the line goes on to it toward the next
    // peak, or level where none is known.
    if let Some(&[x, level]) = points.last()
        && x < 1.0
    {
        let to = peaks.get(shown).map_or(level, |&next| along(&[[x, level], next], 1.0));
        points.push([1.0, to]);
    }
}

/// The fill from `from` to the right edge, a box per column: its sides, and
/// the levels of the line of the floors and of the line of the peaks there. A
/// column's own lowest level would not do: some columns hold a floor and some
/// only a flank, so the foot would be uneven where the sound is not.
fn fill(line: &[[f32; 2]], floors: &[[f32; 2]], from: f32) -> Vec<[f32; 4]> {
    let level = |x: f32| [along(floors, x), along(line, x)];
    let (mut left, mut ends) = (from, level(from));
    let mut spans = Vec::new();
    for right in (1..=COLUMNS).map(side).filter(|&x| x > from) {
        let next = level(right);
        // The nearer of its two sides, so no box stands out of the band.
        let foot = ends[0].max(next[0]);
        spans.push([left, right, foot, ends[1].min(next[1]).max(foot)]);
        (left, ends) = (right, next);
    }
    spans
}

/// The height of `line` at the place `x`.
fn along(line: &[[f32; 2]], x: f32) -> f32 {
    let after = line.partition_point(|point| point[0] <= x);
    match (after.checked_sub(1).map(|before| line[before]), line.get(after)) {
        (Some([x0, y0]), Some(&[x1, y1])) => y0 + (y1 - y0) * (x - x0) / (x1 - x0),
        (Some([_, y]), None) | (None, Some(&[_, y])) => y,
        (None, None) => 0.0,
    }
}

#[cfg(test)]
mod tests;
