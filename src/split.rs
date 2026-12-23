#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Split {
    Down,
    Right,
    MoveDown,
    MoveRight,
}

impl Split {
    pub fn parse(flag: &str) -> Option<Self> {
        match flag {
            "-b" => Some(Self::Down),
            "-r" => Some(Self::Right),
            "-bm" => Some(Self::MoveDown),
            "-rm" => Some(Self::MoveRight),
            _ => None,
        }
    }
}
