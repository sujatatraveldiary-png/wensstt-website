/// The six block faces, in Minecraft's coordinates (x east, y up, z south).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Direction {
    pub const ALL: [Direction; 6] =
        [Direction::Down, Direction::Up, Direction::North, Direction::South, Direction::West, Direction::East];

    pub fn vector(self) -> (i32, i32, i32) {
        match self {
            Direction::Down => (0, -1, 0),
            Direction::Up => (0, 1, 0),
            Direction::North => (0, 0, -1),
            Direction::South => (0, 0, 1),
            Direction::West => (-1, 0, 0),
            Direction::East => (1, 0, 0),
        }
    }

    pub fn dx(self) -> i32 {
        self.vector().0
    }

    pub fn dy(self) -> i32 {
        self.vector().1
    }

    pub fn dz(self) -> i32 {
        self.vector().2
    }

    pub fn by_name(name: &str) -> Option<Direction> {
        Some(match name {
            "down" | "bottom" => Direction::Down,
            "up" | "top" => Direction::Up,
            "north" => Direction::North,
            "south" => Direction::South,
            "west" => Direction::West,
            "east" => Direction::East,
            _ => return None,
        })
    }

    /// The direction closest to a vector (first one wins a tie, in `ALL` order).
    pub fn from_vector(x: f64, y: f64, z: f64) -> Direction {
        let mut best = Direction::Up;
        let mut best_dot = -2.0;
        for d in Direction::ALL {
            let dot = d.dx() as f64 * x + d.dy() as f64 * y + d.dz() as f64 * z;
            if dot > best_dot {
                best_dot = dot;
                best = d;
            }
        }
        best
    }

    /// Minecraft's fixed face brightness: top brightest, bottom darkest.
    pub fn shade(self) -> f32 {
        match self {
            Direction::Up => 1.0,
            Direction::Down => 0.5,
            Direction::North | Direction::South => 0.8,
            Direction::West | Direction::East => 0.6,
        }
    }

    pub fn opposite(self) -> Direction {
        match self {
            Direction::North => Direction::South,
            Direction::South => Direction::North,
            Direction::West => Direction::East,
            Direction::East => Direction::West,
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
        }
    }

    pub fn clockwise(self) -> Direction {
        match self {
            Direction::North => Direction::East,
            Direction::East => Direction::South,
            Direction::South => Direction::West,
            Direction::West => Direction::North,
            d => d,
        }
    }
}
