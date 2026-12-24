//! A level turned into squares, lines, and text, in finished pixels
//! (patch-library.md, The picture).

use crate::curve::{self, Curve, Field, Tile};
use crate::layout::{Columns, Edge, Heights, Pair, Room, Spaces};
use crate::{Level, LevelTile, Link, LinkKind, TileIcon};
use kudelma_style::text::{fit_label, text_width};
use kudelma_style::{Icon, Picture, Style};
use kudelma_ui_core::{Color, Point, Rect, Size};
use std::collections::BTreeMap;

/// The width of the library site's column of text, which a picture fits
/// when it can.
pub const SITE_WIDTH: f32 = 928.0;
/// From a square's top edge up to the baseline of its name.
const UNDER_NAME: f32 = 6.0;
/// The least space between two names side by side.
const BETWEEN_NAMES: f32 = 4.0;
/// How much wider a name may be drawn than the width table says. The table
/// is measured from the app's font, so a name is never wider.
const WIDER: f32 = 1.0;
/// The most lines a name takes.
const MOST_LINES: usize = 2;
/// How far under its square a module's line to itself runs.
const OWN_LOOP: f32 = 8.0;

/// A tile as drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnTile {
    /// Its square.
    pub square: Rect,
    /// Its whole name, with the number the picture leaves out.
    pub title: String,
    /// The name's lines as they fit, each with the middle of its baseline.
    pub lines: Vec<(Point, String)>,
    /// Its icon and the place it fills. `None` for an empty slot, whose
    /// square is a dashed outline.
    pub icon: Option<(Rect, Icon)>,
}

/// One step of a line, from where the step before it ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// Straight to a point.
    Line(Point),
    /// A curve with two control points, to the third.
    Curve([Point; 3]),
}

/// A line from one tile to another.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnLine {
    /// Where it starts.
    pub start: Point,
    /// Its way from there.
    pub steps: Vec<Step>,
    /// Its colour.
    pub colour: Color,
    /// Its thickness.
    pub width: f32,
    /// The length of its marks and of the gaps between them, or `None` for
    /// a solid line.
    pub dash: Option<f32>,
}

/// A picture, ready to draw: the lines, then the squares over them, then
/// the names and icons.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    /// Its size in pixels.
    pub size: Size,
    /// The size of every name.
    pub text_size: f32,
    /// The lines.
    pub lines: Vec<DrawnLine>,
    /// The tiles, in the order of the level's.
    pub tiles: Vec<DrawnTile>,
}

/// The places of columns.
#[derive(Clone, Copy)]
struct Across {
    /// The left edge of the first column.
    start: f32,
    /// A square's side.
    square: f32,
    /// The space between two columns.
    gap: f32,
}

impl Across {
    /// The columns of a picture of `count`, with the widest gap that fits
    /// `width`, and the least one when none does. In whole pixels.
    fn new(count: usize, picture: &Picture, width: f32) -> Self {
        let between = count.saturating_sub(1).max(1) as f32;
        let square = picture.square;
        // A name may reach half a gap out on each side of the picture.
        let room = width - 2.0 * picture.margin - count as f32 * square;
        let gap = (room / (between + 1.0)).floor();
        let gap = gap.min(picture.column_gap).max(picture.least_column_gap);
        Self {
            start: (picture.margin + gap / 2.0).floor(),
            square,
            gap,
        }
    }

    /// From one column's left edge to the next.
    fn pitch(self) -> f32 {
        self.square + self.gap
    }

    /// A column's left edge.
    fn left(self, column: usize) -> f32 {
        self.start + column as f32 * self.pitch()
    }

    /// A column's right edge.
    fn right(self, column: usize) -> f32 {
        self.left(column) + self.square
    }

    /// The width of a picture of `count` columns.
    fn width(self, count: usize) -> f32 {
        self.right(count.saturating_sub(1)) + self.start
    }
}

impl Drawing {
    /// Draws `level` in `style`, no wider than `width` where the least gap
    /// between columns allows it.
    pub fn new(level: &Level, style: &Style, width: f32) -> Self {
        let picture = &style.picture;
        let ids: BTreeMap<u32, usize> = level.tiles.iter().enumerate().map(|(at, tile)| (tile.id, at)).collect();
        let pair = |link: &Link| -> Option<Pair> { Some((*ids.get(&link.from)?, *ids.get(&link.to)?)) };
        let links: Vec<(Pair, &Link)> = level
            .links
            .iter()
            .filter_map(|link| Some((pair(link)?, link)))
            .collect();
        let edges: Vec<Edge> = links
            .iter()
            .map(|(pair, link)| Edge {
                pair: *pair,
                cable: matches!(link.kind, LinkKind::Cable { .. }),
            })
            .collect();
        let sinks: Vec<bool> = level.tiles.iter().map(|tile| tile.sink).collect();
        let columns = Columns::new(&sinks, &edges);
        let across = Across::new(columns.count(), picture, width);

        let text_size = style.type_scale.small;
        let line_height = (text_size * style.type_scale.line_height).ceil();
        let room = across.pitch() - BETWEEN_NAMES;
        let names: Vec<Vec<String>> = level
            .tiles
            .iter()
            .map(|tile| wrap(&tile.name, room, text_size * WIDER, MOST_LINES))
            .collect();
        let half = picture.square / 2.0;
        let mut rooms: Vec<Room> = names
            .iter()
            .map(|lines| Room {
                above: (half + UNDER_NAME + lines.len() as f32 * line_height).ceil(),
                below: half.ceil(),
            })
            .collect();
        for &(from, _) in columns.back.iter().filter(|(from, to)| from == to) {
            rooms[from].below = (half + OWN_LOOP).ceil();
        }
        let spaces = Spaces {
            row: picture.row,
            lane: picture.lane,
            clear: picture.clear,
        };
        let heights = Heights::new(&columns, &rooms, spaces);
        let mut places = Places::new(&columns, &heights, &rooms, across, picture, width);
        places.shift(picture.margin);

        let size = Size::new(places.width, places.bottom + picture.margin);
        let lines = Lines {
            links: &links,
            back: columns.back.clone(),
            rooms: &rooms,
            middles: &places.middles,
            size,
        };
        Self::finish(level, style, names, lines, text_size, line_height)
    }

    /// Draws `level` in `style` at the places of icons view's tightened
    /// layout (zoom-to-icons.md, The layout): each tile at `tight`'s column
    /// and row, from the left and top of the picture.
    pub fn placed(level: &Level, style: &Style, tight: &crate::Tight) -> Self {
        let picture = &style.picture;
        let ids: BTreeMap<u32, usize> = level.tiles.iter().enumerate().map(|(at, tile)| (tile.id, at)).collect();
        let links: Vec<(Pair, &Link)> = level
            .links
            .iter()
            .filter_map(|link| Some(((*ids.get(&link.from)?, *ids.get(&link.to)?), link)))
            .collect();
        // In the app the names sit beside 14 px text, so they take the
        // smallest text size of 12 px or more, not the site's 11 px
        // (zoom-to-icons.md, rule 5).
        let text_size = style.type_scale.body;
        let line_height = (text_size * style.type_scale.line_height).ceil();
        let pitch = picture.square + picture.column_gap;
        // Each name is one line, whole: a second line would sit closer to
        // the square above than to its own (zoom-to-icons.md, rule 5).
        let names: Vec<Vec<String>> = level.tiles.iter().map(|tile| vec![tile.name.clone()]).collect();
        let widths: Vec<f32> = level
            .tiles
            .iter()
            .map(|tile| text_width(&tile.name, text_size * WIDER))
            .collect();
        let half = picture.square / 2.0;
        let mut rooms: Vec<Room> = names
            .iter()
            .map(|lines| Room {
                above: (half + UNDER_NAME + lines.len() as f32 * line_height).ceil(),
                below: half.ceil(),
            })
            .collect();
        let back: Vec<Pair> = links
            .iter()
            .map(|(pair, _)| *pair)
            .filter(|&(from, to)| tight.columns.get(to) <= tight.columns.get(from))
            .collect();
        for &(from, _) in back.iter().filter(|(from, to)| from == to) {
            rooms[from].below = (half + OWN_LOOP).ceil();
        }
        let count = level.tiles.len().min(tight.columns.len());
        let base = |tile: usize| {
            let column = tight.columns[tile];
            column as f32 * pitch + tight.apart_columns[column] as f32 * picture.apart_column
        };
        let shift = name_room(tight, count, &widths, &base);
        let x = |tile: usize| base(tile) + shift[tight.columns[tile]];
        let y = |tile: usize| {
            let row = tight.rows[tile];
            row as f32 * picture.row + tight.apart_rows[row] as f32 * picture.apart_row
        };
        let top = (0..count).map(|tile| y(tile) - rooms[tile].above).fold(0.0, f32::min);
        // A name wider than its square runs past it on both sides, so the
        // picture's edge leaves room for the widest one in the first column.
        let reach = |tile: usize| half.max(widths[tile] / 2.0);
        let past = (0..count).map(|tile| x(tile) + half - reach(tile)).fold(0.0, f32::min);
        let left = picture.margin + picture.column_gap / 2.0 - past;
        let middles: Vec<Point> = (0..count)
            .map(|tile| Point::new(left + x(tile) + half, picture.margin - top + y(tile)))
            .collect();
        let right = middles
            .iter()
            .enumerate()
            .map(|(tile, m)| m.x + reach(tile))
            .fold(0.0, f32::max);
        let bottom = middles
            .iter()
            .zip(&rooms)
            .map(|(m, room)| m.y + room.below)
            .fold(0.0, f32::max);
        let size = Size::new(right + left, bottom + picture.margin);
        let lines = Lines {
            links: &links,
            back,
            rooms: &rooms,
            middles: &middles,
            size,
        };
        Self::finish(level, style, names, lines, text_size, line_height)
    }

    /// Routes the lines between tiles already placed, and draws them and
    /// the tiles.
    fn finish(
        level: &Level,
        style: &Style,
        names: Vec<Vec<String>>,
        placed: Lines<'_>,
        text_size: f32,
        line_height: f32,
    ) -> Self {
        let picture = &style.picture;
        let half = picture.square / 2.0;
        let Lines {
            links,
            back: back_pairs,
            rooms,
            middles,
            size,
        } = placed;
        let mut tiles: Vec<Tile> = middles
            .iter()
            .zip(rooms)
            .map(|(middle, room)| {
                let at = Point::new(middle.x - half, middle.y - room.above);
                Tile {
                    rect: Rect::new(at, Size::new(picture.square, room.above + half)),
                    square: middle.y - half,
                }
            })
            .collect();
        // Other lines keep off a module's own loop.
        for &(from, _) in back_pairs.iter().filter(|(from, to)| from == to) {
            tiles[from].rect.height += OWN_LOOP;
        }
        let ends = |from: usize, to: usize| {
            let (a, b) = (middles[from], middles[to]);
            (Point::new(a.x + half, a.y), Point::new(b.x - half, b.y))
        };
        let mut field = Field {
            tiles: &tiles,
            plain: &[],
            size: (size.width, size.height),
        };
        let plain: Vec<Option<Curve>> = links
            .iter()
            .map(|((from, to), _)| {
                let (start, end) = ends(*from, *to);
                field.plain(start, end, (*from, *to))
            })
            .collect();
        let drawn: Vec<Vec<Point>> = plain
            .iter()
            .flatten()
            .map(|curve| curve::some(curve).collect())
            .collect();
        field.plain = &drawn;
        // The shortest loop is nearest the tiles, and the longer ones keep
        // off it.
        let mut back: Vec<Pair> = back_pairs;
        let length = |&(from, to): &Pair| {
            let (start, end) = ends(from, to);
            start.x - end.x
        };
        back.sort_by(|a, b| (a.0 != a.1).cmp(&(b.0 != b.1)).then(length(a).total_cmp(&length(b))));
        let mut loops: Vec<(f32, f32, f32)> = Vec::new();
        let mut rounds: BTreeMap<Pair, [Curve; 2]> = BTreeMap::new();
        for pair in back {
            let (start, end) = ends(pair.0, pair.1);
            let round = if pair.0 == pair.1 {
                Some(own_loop(start, end, start.y + half + OWN_LOOP))
            } else {
                field.round(start, end, pair, &loops)
            };
            if let Some(round) = round {
                loops.push((end.x, start.x, round[1][0].y));
                rounds.insert(pair, round);
            }
        }
        let lines = links.iter().zip(&plain).map(|(((from, to), link), plain)| {
            let (start, end) = ends(*from, *to);
            let curve = |[_, a, b, to]: Curve| Step::Curve([a, b, to]);
            let steps = match plain {
                Some(_) if start.y == end.y => vec![Step::Line(end)],
                Some(plain) => vec![curve(*plain)],
                None => match rounds.get(&(*from, *to)) {
                    Some(round) => round.map(curve).to_vec(),
                    None => field.line(start, end, (*from, *to)).into_iter().map(curve).collect(),
                },
            };
            let (colour, width, dash) = look(link, style);
            DrawnLine {
                start,
                steps,
                colour,
                width,
                dash,
            }
        });
        let tiles = level.tiles.iter().zip(names).zip(middles);
        Self {
            size,
            text_size,
            lines: lines.collect(),
            tiles: tiles
                .map(|((tile, name), middle)| draw_tile(tile, name, *middle, line_height, style))
                .collect(),
        }
    }
}

/// Tiles already placed, and the lines to route between them.
struct Lines<'a> {
    /// Each line's pair of tiles and its link.
    links: &'a [(Pair, &'a Link)],
    /// The pairs whose line goes back, or to its own tile.
    back: Vec<Pair>,
    /// The room each tile takes above and below its middle.
    rooms: &'a [Room],
    /// The middle of each tile's square.
    middles: &'a [Point],
    /// The picture's size.
    size: Size,
}

/// A line's colour, thickness, and dash.
fn look(link: &Link, style: &Style) -> (Color, f32, Option<f32>) {
    let (picture, map) = (&style.picture, &style.canvas.map);
    match link.kind {
        LinkKind::Cable { stereo } => {
            let width = if stereo { picture.stereo_line } else { picture.line };
            (style.signal(link.signal), width, None)
        }
        LinkKind::Modulation { enabled } => {
            let dash = if enabled { map.dash } else { map.off_dash };
            (style.roles.assignment, picture.line, Some(dash))
        }
    }
}

/// Where everything is, in the picture's own pixels.
struct Places {
    /// The middle of each tile's square.
    middles: Vec<Point>,
    top: f32,
    bottom: f32,
    width: f32,
}

impl Places {
    /// Places the columns' tiles, then the tiles with no lines in rows
    /// under everything.
    fn new(
        columns: &Columns,
        heights: &Heights,
        rooms: &[Room],
        across: Across,
        picture: &Picture,
        width: f32,
    ) -> Self {
        let (mut top, mut bottom) = (f32::INFINITY, f32::NEG_INFINITY);
        let mut cover = |above: f32, below: f32| {
            top = top.min(above);
            bottom = bottom.max(below);
        };
        let half = across.square / 2.0;
        let mut middles = vec![Point::ORIGIN; rooms.len()];
        let mut loose = Vec::new();
        for (tile, column) in columns.of.iter().enumerate() {
            let Some(column) = column else {
                loose.push(tile);
                continue;
            };
            let y = heights.tiles[tile];
            middles[tile] = Point::new(across.left(*column) + half, y);
            cover(y - rooms[tile].above, y + rooms[tile].below);
        }
        for &lane in heights.lanes.iter().flatten().chain(heights.back.iter().flatten()) {
            cover(lane, lane);
        }
        let fits = ((width - 2.0 * across.start + across.gap) / across.pitch())
            .floor()
            .max(1.0) as usize;
        let per_row = columns.count().max(fits);
        for row in loose.chunks(per_row) {
            let above = row.iter().map(|&tile| rooms[tile].above).fold(0.0, f32::max);
            let y = if bottom.is_finite() {
                bottom + 2.0 * picture.clear + above
            } else {
                0.0
            };
            for (column, &tile) in row.iter().enumerate() {
                middles[tile] = Point::new(across.left(column) + half, y);
            }
            top = top.min(y - above);
            bottom = y + half;
        }
        if !top.is_finite() {
            (top, bottom) = (0.0, 0.0);
        }
        Self {
            middles,
            top,
            bottom,
            width: across.width(columns.count().max(loose.len().min(per_row))),
        }
    }

    /// Moves everything so that the picture starts `margin` from its top.
    fn shift(&mut self, margin: f32) {
        let by = margin - self.top;
        self.middles.iter_mut().for_each(|middle| middle.y += by);
        self.top += by;
        self.bottom += by;
    }
}

/// A module's line to itself: two curves that meet at `low`, under its
/// square.
fn own_loop(start: Point, end: Point, low: f32) -> [Curve; 2] {
    let middle = Point::new((start.x + end.x) / 2.0, low);
    let p = Point::new;
    // This far out, the curve goes round the square's corner.
    let (out, under) = (28.0, (start.x - end.x) / 2.0 + 8.0);
    [
        [start, p(start.x + out, start.y), p(middle.x + under, low), middle],
        [middle, p(middle.x - under, low), p(end.x - out, end.y), end],
    ]
}

/// How far each column of a tightened layout moves right so that no name
/// runs over the next one in its row: each pair of neighbours in a row is
/// kept `BETWEEN_NAMES` apart, and a column moves at least as far as the one
/// before it, so the order stays. `base` is a tile's left edge before.
fn name_room(tight: &crate::Tight, count: usize, widths: &[f32], base: &dyn Fn(usize) -> f32) -> Vec<f32> {
    let columns = tight.columns.iter().take(count).max().map_or(0, |last| last + 1);
    let mut shift = vec![0.0_f32; columns];
    for column in 1..columns {
        shift[column] = shift[column - 1];
        for b in (0..count).filter(|&b| tight.columns[b] == column) {
            // The nearest name to the left in the same row.
            let left = (0..count)
                .filter(|&a| tight.rows[a] == tight.rows[b] && tight.columns[a] < column)
                .max_by_key(|&a| tight.columns[a]);
            if let Some(a) = left {
                let needed = (widths[a] + widths[b]) / 2.0 + BETWEEN_NAMES;
                let apart = base(b) - base(a) + shift[column] - shift[tight.columns[a]];
                shift[column] += (needed - apart).max(0.0);
            }
        }
    }
    shift
}

/// A tile's square around `middle`, with its name above it and its icon
/// inside.
fn draw_tile(tile: &LevelTile, name: Vec<String>, middle: Point, line_height: f32, style: &Style) -> DrawnTile {
    let picture = &style.picture;
    let around = |side: f32| {
        Rect::new(
            Point::new(middle.x - side / 2.0, middle.y - side / 2.0),
            Size::new(side, side),
        )
    };
    let square = around(picture.square);
    let icon = match tile.icon {
        TileIcon::Module(id) => Some(kudelma_style::module_icon(id).unwrap_or(style.icons.unknown)),
        TileIcon::SubPatch => Some(style.icons.sub_patch),
        TileIcon::Unknown => Some(style.icons.unknown),
        TileIcon::Empty => None,
    };
    let count = name.len();
    let lines = name.into_iter().enumerate().map(|(line, text)| {
        let up = UNDER_NAME + (count - 1 - line) as f32 * line_height;
        (Point::new(middle.x, square.y - up), text)
    });
    DrawnTile {
        square,
        title: tile.title(),
        lines: lines.collect(),
        icon: icon.map(|icon| (around(picture.icon), icon)),
    }
}

/// A name broken at its spaces, and after its hyphens, into at most `most`
/// lines, cut with "…" where it does not fit.
pub(crate) fn wrap(name: &str, width: f32, size: f32, most: usize) -> Vec<String> {
    // Each part with what joins it to the one before on the same line.
    let mut parts: Vec<(&str, &str)> = Vec::new();
    for word in name.split_whitespace() {
        let pieces = word.split_inclusive('-').enumerate();
        parts.extend(pieces.map(|(at, piece)| (if at == 0 { " " } else { "" }, piece)));
    }
    let fits = |text: &str| text_width(text, size) <= width;
    let mut lines: Vec<String> = Vec::new();
    let mut rest = String::new();
    for &(join, part) in &parts {
        if !rest.is_empty() {
            rest = rest + join + part;
            continue;
        }
        let more = lines.len() < most;
        match lines.last_mut() {
            Some(line) if fits(&format!("{line}{join}{part}")) => {
                line.push_str(join);
                line.push_str(part);
            }
            _ if more => lines.push(part.to_owned()),
            // What is left joins the last line, which is then cut.
            _ => rest = join.to_owned() + part,
        }
    }
    if let Some(last) = lines.last_mut() {
        last.push_str(&rest);
    }
    lines
        .iter()
        .map(|line| fit_label(line, width, size).into_owned())
        .collect()
}
