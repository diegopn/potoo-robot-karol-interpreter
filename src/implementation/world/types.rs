use super::super::canonical;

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
