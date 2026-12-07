use std::{
    collections::{HashMap, HashSet},
    fmt,
    path::Path,
};

use super::canonical;

const MAX_WORLD_CELLS: u64 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub source: String,
    pub line: usize,
    pub column: usize,
}

impl Default for Span {
    fn default() -> Self {
        Self {
            source: "<source>".to_owned(),
            line: 1,
            column: 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}:{}: {}",
            self.span.source, self.span.line, self.span.column, self.message
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}:{}: {}",
            self.span.source, self.span.line, self.span.column, self.message
        )
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug)]
pub enum RunError {
    Parse(Vec<Diagnostic>),
    Runtime(RuntimeError),
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(diagnostics) => {
                for (index, diagnostic) in diagnostics.iter().enumerate() {
                    if index > 0 {
                        writeln!(formatter)?;
                    }
                    write!(formatter, "{diagnostic}")?;
                }
                Ok(())
            }
            Self::Runtime(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for RunError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Position {
    pub x: u32,
    pub y: u32,
    pub z: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    pub fn left(self) -> Self {
        match self {
            Self::North => Self::West,
            Self::West => Self::South,
            Self::South => Self::East,
            Self::East => Self::North,
        }
    }

    pub fn right(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }

    pub fn opposite(self) -> Self {
        self.left().left()
    }

    pub fn from_name(value: &str) -> Option<Self> {
        match canonical(value).as_str() {
            "NORDEN" | "NORTH" | "N" => Some(Self::North),
            "OSTEN" | "EAST" | "O" | "E" => Some(Self::East),
            "SUDEN" | "SÜDEN" | "SOUTH" | "S" => Some(Self::South),
            "WESTEN" | "WEST" | "W" => Some(Self::West),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    Red,
    Yellow,
    Blue,
    Green,
    Black,
}

impl Color {
    pub fn from_name(value: &str) -> Option<Self> {
        match canonical(value).as_str() {
            "ROT" | "RED" => Some(Self::Red),
            "GELB" | "YELLOW" => Some(Self::Yellow),
            "BLAU" | "BLUE" => Some(Self::Blue),
            "GRÜN" | "GRUEN" | "GREEN" => Some(Self::Green),
            "SCHWARZ" | "BLACK" => Some(Self::Black),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "rot",
            Self::Yellow => "gelb",
            Self::Blue => "blau",
            Self::Green => "grün",
            Self::Black => "schwarz",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldError {
    pub message: String,
}

impl fmt::Display for WorldError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for WorldError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldEvent {
    Moved { from: Position, to: Position },
    Turned { direction: Direction },
    BrickPlaced { position: Position, color: Color },
    BrickPickedUp { position: Position, color: Color },
    MarkSet { position: Position, color: Color },
    MarkCleared { position: Position },
    Waited { milliseconds: u64 },
    Tone,
    SpeedChanged { fast: bool },
    ProgramEnded,
}

/// The mutable Robot Karol world, independent of any editor or desktop interface.
pub struct World {
    width: u32,
    length: u32,
    height: u32,
    pub(in crate::implementation) robot: Position,
    pub(in crate::implementation) direction: Direction,
    maximum_jump_height: u32,
    bricks: HashMap<(u32, u32), Vec<Color>>,
    pub(in crate::implementation) marks: HashMap<(u32, u32), Color>,
    cuboids: HashSet<(u32, u32)>,
    walls: HashSet<((u32, u32), Direction)>,
    pub(in crate::implementation) backpack: Option<u64>,
    pub(in crate::implementation) backpack_capacity: Option<u64>,
    pub(in crate::implementation) backpack_monitoring: bool,
    pub(in crate::implementation) fast: bool,
}

impl World {
    pub fn new(width: u32, length: u32, height: u32) -> Result<Self, WorldError> {
        if width == 0 || length == 0 || height == 0 {
            return Err(WorldError {
                message: "world width, length, and height must be positive".to_owned(),
            });
        }
        if u64::from(width) * u64::from(length) > MAX_WORLD_CELLS {
            return Err(WorldError {
                message: "world exceeds the one-million-cell limit".to_owned(),
            });
        }
        Ok(Self {
            width,
            length,
            height,
            robot: Position { x: 1, y: 1, z: 0 },
            direction: Direction::East,
            maximum_jump_height: 1,
            bricks: HashMap::new(),
            marks: HashMap::new(),
            cuboids: HashSet::new(),
            walls: HashSet::new(),
            backpack: None,
            backpack_capacity: None,
            backpack_monitoring: true,
            fast: false,
        })
    }

    pub fn standard() -> Self {
        Self::new(10, 10, 10).expect("the standard world dimensions are valid")
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn length(&self) -> u32 {
        self.length
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn robot_position(&self) -> Position {
        self.robot
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    pub fn maximum_jump_height(&self) -> u32 {
        self.maximum_jump_height
    }

    pub fn backpack_count(&self) -> Option<u64> {
        self.backpack
    }

    pub fn backpack_capacity(&self) -> Option<u64> {
        self.backpack_capacity
    }

    pub fn backpack_monitoring(&self) -> bool {
        self.backpack_monitoring
    }

    pub fn is_fast(&self) -> bool {
        self.fast
    }

    pub fn brick_count_at(&self, x: u32, y: u32) -> usize {
        self.bricks.get(&(x, y)).map_or(0, Vec::len)
    }

    pub fn bricks_at(&self, x: u32, y: u32) -> &[Color] {
        self.bricks.get(&(x, y)).map_or(&[], Vec::as_slice)
    }

    pub fn mark_at(&self, x: u32, y: u32) -> Option<Color> {
        self.marks.get(&(x, y)).copied()
    }

    pub fn has_cuboid(&self, x: u32, y: u32) -> bool {
        self.cuboids.contains(&(x, y))
    }

    pub fn brick_stacks(&self) -> Vec<(u32, u32, Vec<Color>)> {
        self.brick_stacks_iter()
            .map(|(x, y, colors)| (x, y, colors.to_vec()))
            .collect()
    }

    /// Iterates brick stacks in stable order without cloning their contents.
    pub fn brick_stacks_iter(&self) -> impl Iterator<Item = (u32, u32, &[Color])> + '_ {
        let mut positions = self.bricks.keys().copied().collect::<Vec<_>>();
        positions.sort_by_key(|(x, y)| (*y, *x));
        positions.into_iter().map(move |(x, y)| {
            let colors = self
                .bricks
                .get(&(x, y))
                .expect("sorted brick position came from this world");
            (x, y, colors.as_slice())
        })
    }

    pub fn marks(&self) -> Vec<(u32, u32, Color)> {
        self.marks_iter().collect()
    }

    /// Iterates marks in stable order without copying an intermediate snapshot.
    pub fn marks_iter(&self) -> impl Iterator<Item = (u32, u32, Color)> + '_ {
        let mut positions = self.marks.keys().copied().collect::<Vec<_>>();
        positions.sort_by_key(|(x, y)| (*y, *x));
        positions.into_iter().map(move |(x, y)| {
            let color = self
                .marks
                .get(&(x, y))
                .copied()
                .expect("sorted mark position came from this world");
            (x, y, color)
        })
    }

    pub fn cuboids(&self) -> Vec<(u32, u32)> {
        self.cuboids_iter().collect()
    }

    /// Iterates cuboids in stable order without copying an intermediate snapshot.
    pub fn cuboids_iter(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let mut positions = self.cuboids.iter().copied().collect::<Vec<_>>();
        positions.sort_by_key(|(x, y)| (*y, *x));
        positions.into_iter()
    }

    pub fn set_robot(&mut self, x: u32, y: u32, direction: Direction) -> Result<(), WorldError> {
        self.ensure_cell(x, y)?;
        if self.cuboids.contains(&(x, y)) {
            return Err(WorldError {
                message: "the robot cannot start inside a cuboid".to_owned(),
            });
        }
        self.robot = Position {
            x,
            y,
            z: self.brick_count_at(x, y) as u32,
        };
        self.direction = direction;
        Ok(())
    }

    pub fn set_maximum_jump_height(&mut self, value: u32) {
        self.maximum_jump_height = value;
    }

    pub fn set_backpack(
        &mut self,
        count: Option<u64>,
        capacity: Option<u64>,
    ) -> Result<(), WorldError> {
        if capacity.is_some() && count.is_none() {
            return Err(WorldError {
                message: "a finite backpack capacity requires a tracked brick count".to_owned(),
            });
        }
        if capacity.is_some_and(|capacity| count.is_some_and(|count| count > capacity)) {
            return Err(WorldError {
                message: "backpack count exceeds its capacity".to_owned(),
            });
        }
        self.backpack = count;
        self.backpack_capacity = capacity;
        Ok(())
    }

    pub fn set_backpack_monitoring(&mut self, enabled: bool) {
        self.backpack_monitoring = enabled;
    }

    pub fn set_bricks(&mut self, x: u32, y: u32, colors: Vec<Color>) -> Result<(), WorldError> {
        self.ensure_cell(x, y)?;
        if colors.len() > self.height as usize {
            return Err(WorldError {
                message: "brick stack exceeds the world's height".to_owned(),
            });
        }
        if colors.contains(&Color::Black) {
            return Err(WorldError {
                message: "black is reserved for marks and cannot color bricks".to_owned(),
            });
        }
        if self.cuboids.contains(&(x, y)) && !colors.is_empty() {
            return Err(WorldError {
                message: "a cuboid cannot share a cell with bricks".to_owned(),
            });
        }
        if colors.is_empty() {
            self.bricks.remove(&(x, y));
        } else {
            self.bricks.insert((x, y), colors);
        }
        if self.robot.x == x && self.robot.y == y {
            self.robot.z = self.brick_count_at(x, y) as u32;
        }
        Ok(())
    }

    pub fn set_mark(&mut self, x: u32, y: u32, color: Option<Color>) -> Result<(), WorldError> {
        self.ensure_cell(x, y)?;
        if let Some(color) = color {
            self.marks.insert((x, y), color);
        } else {
            self.marks.remove(&(x, y));
        }
        Ok(())
    }

    pub fn set_cuboid(&mut self, x: u32, y: u32, present: bool) -> Result<(), WorldError> {
        self.ensure_cell(x, y)?;
        if present && (self.robot.x == x && self.robot.y == y || self.brick_count_at(x, y) > 0) {
            return Err(WorldError {
                message: "a cuboid cannot share a cell with the robot or bricks".to_owned(),
            });
        }
        if present {
            self.cuboids.insert((x, y));
        } else {
            self.cuboids.remove(&(x, y));
        }
        Ok(())
    }

    pub fn add_wall(&mut self, x: u32, y: u32, direction: Direction) -> Result<(), WorldError> {
        self.ensure_cell(x, y)?;
        self.walls.insert(((x, y), direction));
        if let Some((next_x, next_y)) = self.neighbor_xy(x, y, direction)
            && self.contains(next_x, next_y)
        {
            self.walls.insert(((next_x, next_y), direction.opposite()));
        }
        Ok(())
    }

    pub fn front_is_wall(&self) -> bool {
        let Some((x, y)) = self.neighbor_xy(self.robot.x, self.robot.y, self.direction) else {
            return true;
        };
        if !self.contains(x, y)
            || self.cuboids.contains(&(x, y))
            || self
                .walls
                .contains(&((self.robot.x, self.robot.y), self.direction))
        {
            return true;
        }
        let target_height = self.brick_count_at(x, y) as u32;
        self.robot.z.abs_diff(target_height) > self.maximum_jump_height
    }

    pub(in crate::implementation) fn front_cell(&self) -> Option<(u32, u32)> {
        let (x, y) = self.neighbor_xy(self.robot.x, self.robot.y, self.direction)?;
        if !self.contains(x, y)
            || self.cuboids.contains(&(x, y))
            || self
                .walls
                .contains(&((self.robot.x, self.robot.y), self.direction))
        {
            None
        } else {
            Some((x, y))
        }
    }

    fn ensure_cell(&self, x: u32, y: u32) -> Result<(), WorldError> {
        if self.contains(x, y) {
            Ok(())
        } else {
            Err(WorldError {
                message: format!("cell ({x}, {y}) is outside the world"),
            })
        }
    }

    fn contains(&self, x: u32, y: u32) -> bool {
        (1..=self.width).contains(&x) && (1..=self.length).contains(&y)
    }

    fn neighbor_xy(&self, x: u32, y: u32, direction: Direction) -> Option<(u32, u32)> {
        match direction {
            Direction::North => y.checked_add(1).map(|next| (x, next)),
            Direction::East => x.checked_add(1).map(|next| (next, y)),
            Direction::South => y.checked_sub(1).map(|next| (x, next)),
            Direction::West => x.checked_sub(1).map(|next| (next, y)),
        }
    }

    pub(in crate::implementation) fn move_forward(
        &mut self,
    ) -> Result<(Position, Position), String> {
        if self.front_is_wall() {
            return Err(
                "Karol cannot step forward: a wall, cuboid, or excessive height blocks the way"
                    .to_owned(),
            );
        }
        let (x, y) = self
            .neighbor_xy(self.robot.x, self.robot.y, self.direction)
            .expect("a clear neighboring cell has coordinates");
        let from = self.robot;
        self.robot = Position {
            x,
            y,
            z: self.brick_count_at(x, y) as u32,
        };
        Ok((from, self.robot))
    }

    pub(in crate::implementation) fn place_brick(
        &mut self,
        color: Color,
    ) -> Result<Position, String> {
        let (x, y) = self
            .neighbor_xy(self.robot.x, self.robot.y, self.direction)
            .ok_or_else(|| "Karol cannot place a brick beyond the world boundary".to_owned())?;
        self.ensure_cell(x, y).map_err(|error| error.message)?;
        if self.cuboids.contains(&(x, y))
            || self
                .walls
                .contains(&((self.robot.x, self.robot.y), self.direction))
        {
            return Err("Karol cannot place a brick against a wall or cuboid".to_owned());
        }
        if self.brick_count_at(x, y) >= self.height as usize {
            return Err("the brick stack has reached the world's maximum height".to_owned());
        }
        if self.backpack_monitoring && self.backpack == Some(0) {
            return Err("Karol has no brick in the backpack".to_owned());
        }
        self.bricks.entry((x, y)).or_default().push(color);
        if self.backpack_monitoring {
            if let Some(count) = &mut self.backpack {
                *count -= 1;
            }
        }
        Ok(Position {
            x,
            y,
            z: self.brick_count_at(x, y) as u32,
        })
    }

    pub(in crate::implementation) fn pick_up_brick(&mut self) -> Result<(Position, Color), String> {
        let (x, y) = self
            .neighbor_xy(self.robot.x, self.robot.y, self.direction)
            .ok_or_else(|| "Karol cannot pick up a brick beyond the world boundary".to_owned())?;
        self.ensure_cell(x, y).map_err(|error| error.message)?;
        if self.cuboids.contains(&(x, y))
            || self
                .walls
                .contains(&((self.robot.x, self.robot.y), self.direction))
        {
            return Err("Karol cannot pick up a brick through a wall or cuboid".to_owned());
        }
        if self.backpack_monitoring && self.backpack == Some(u64::MAX) {
            return Err("backpack count exceeded the supported range".to_owned());
        }
        let color = self
            .bricks
            .get_mut(&(x, y))
            .and_then(Vec::pop)
            .ok_or_else(|| "there is no brick in front of Karol".to_owned())?;
        if self.bricks.get(&(x, y)).is_some_and(Vec::is_empty) {
            self.bricks.remove(&(x, y));
        }
        if self.backpack_monitoring {
            if self
                .backpack_capacity
                .is_some_and(|capacity| self.backpack.is_some_and(|count| count >= capacity))
            {
                self.bricks.entry((x, y)).or_default().push(color);
                return Err("Karol's backpack is full".to_owned());
            }
            if let Some(count) = &mut self.backpack {
                *count += 1;
            }
        }
        Ok((
            Position {
                x,
                y,
                z: self.brick_count_at(x, y) as u32,
            },
            color,
        ))
    }
}

impl Default for World {
    fn default() -> Self {
        Self::standard()
    }
}

/// A host owns the world and receives observable runtime events.
pub trait Host {
    fn world(&self) -> &World;
    fn world_mut(&mut self) -> &mut World;
    fn on_event(&mut self, _event: WorldEvent) {}
}

impl Host for World {
    fn world(&self) -> &World {
        self
    }

    fn world_mut(&mut self) -> &mut World {
        self
    }
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    pub identifier: String,
    pub contents: String,
}

/// Resolves files named by Robot Karol's `Einfügen` library directive.
pub trait SourceResolver {
    fn resolve(&mut self, including: &str, requested: &str) -> Result<SourceFile, String>;
}

/// Resolves library paths relative to the source file that includes them.
pub struct FilesystemResolver;

impl SourceResolver for FilesystemResolver {
    fn resolve(&mut self, including: &str, requested: &str) -> Result<SourceFile, String> {
        let requested_path = Path::new(requested);
        let resolved = if requested_path.is_absolute() {
            requested_path.to_path_buf()
        } else {
            Path::new(including)
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(requested_path)
        };
        let canonical = resolved.canonicalize().map_err(|error| error.to_string())?;
        let contents = std::fs::read_to_string(&canonical).map_err(|error| error.to_string())?;
        Ok(SourceFile {
            identifier: canonical.to_string_lossy().into_owned(),
            contents,
        })
    }
}
