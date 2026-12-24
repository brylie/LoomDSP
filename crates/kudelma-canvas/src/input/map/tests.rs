use super::*;

/// Long solid lines take one mark and dashes take one mark each.
#[test]
fn lines_use_one_mark_per_solid_line_or_dash() {
    let mut marks = Vec::new();
    let start = Point::new(1.0, 2.0);
    let end = Point::new(7.0, 10.0);
    let line = MapLine {
        from: 1,
        to: 2,
        kind: MapLineKind::Signal(kudelma_style::SignalRole::Audio),
        stereo: false,
    };
    line_marks(&mut marks, start, end, line, &kudelma_style::DARK);
    assert_eq!(
        marks,
        [Segment {
            from: start,
            to: end,
            width: kudelma_style::DARK.canvas.map.line,
            colour: kudelma_style::DARK.roles.audio
        }]
    );

    marks.clear();
    let assignment = MapLine {
        kind: MapLineKind::Assignment { enabled: true },
        ..line
    };
    line_marks(&mut marks, start, end, assignment, &kudelma_style::DARK);
    assert_eq!(marks.len(), 2);
    assert_eq!(marks[0].from, start);
    assert_eq!(marks[1].to, end);
}
