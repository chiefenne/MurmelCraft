//! Sinking ships (Schiffe versenken), the rules without a window: two
//! seas of 10 × 10 cells, ten ships each that never touch, a hit shoots
//! again. The marmot plays from what a player sees and nothing more.

/// Cells along each side of a sea.
pub const N: usize = 10;
/// The fleet as played on squared paper: one of five, two of four, three
/// of three and four of two cells.
pub const FLEET: [usize; 10] = [5, 4, 4, 3, 3, 3, 2, 2, 2, 2];

/// A cell: column (A to J) and row (1 to 10), both from 0.
pub type Cell = (usize, usize);

/// Pseudo-random numbers (Marsaglia's xorshift64), so a game can be
/// replayed from its seed.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // the all-zero state would stay zero for good
        Self(seed ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number below `n` (0 when `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 16) % (n.max(1) as u64)) as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    /// Its first cell (the lowest column or row).
    pub at: Cell,
    pub len: usize,
    /// Along the column instead of along the row.
    pub down: bool,
}

impl Ship {
    pub fn cells(self) -> impl Iterator<Item = Cell> {
        (0..self.len).map(move |k| {
            if self.down {
                (self.at.0, self.at.1 + k)
            } else {
                (self.at.0 + k, self.at.1)
            }
        })
    }

    fn inside(self) -> bool {
        self.cells().all(|(c, r)| c < N && r < N)
    }

    /// Whether a cell of the other ship is one of ours or next to one,
    /// also over a corner.
    fn touches(self, other: Ship) -> bool {
        self.cells().any(|a| other.cells().any(|b| near(a, b)))
    }
}

fn near(a: Cell, b: Cell) -> bool {
    a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1
}

/// What a shot did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shot {
    Water,
    Hit,
    Sunk,
}

/// What the other player knows of a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    Unknown,
    Water,
    Hit,
    Sunk,
}

/// One player's ships and the shots at them.
#[derive(Clone, Debug)]
pub struct Fleet {
    pub ships: Vec<Ship>,
    shots: [[bool; N]; N],
}

impl Fleet {
    /// A fleet placed at random, no ship touching another.
    pub fn random(rng: &mut Rng) -> Self {
        loop {
            let mut f = Fleet {
                ships: Vec::with_capacity(FLEET.len()),
                shots: [[false; N]; N],
            };
            for len in FLEET {
                // every place left for it; none left: begin again
                let mut free: Vec<Ship> = Vec::new();
                for down in [false, true] {
                    for c in 0..N {
                        for r in 0..N {
                            let s = Ship {
                                at: (c, r),
                                len,
                                down,
                            };
                            if f.fits(s, None) {
                                free.push(s);
                            }
                        }
                    }
                }
                if free.is_empty() {
                    break;
                }
                f.ships.push(free[rng.below(free.len())]);
            }
            if f.ships.len() == FLEET.len() {
                return f;
            }
        }
    }

    /// Whether `s` lies in the sea and touches no ship but `except`.
    pub fn fits(&self, s: Ship, except: Option<usize>) -> bool {
        s.inside()
            && self
                .ships
                .iter()
                .enumerate()
                .all(|(k, o)| Some(k) == except || !s.touches(*o))
    }

    pub fn ship_at(&self, cell: Cell) -> Option<usize> {
        self.ships.iter().position(|s| s.cells().any(|c| c == cell))
    }

    pub fn shot_at(&self, (c, r): Cell) -> bool {
        self.shots[c][r]
    }

    pub fn is_sunk(&self, ship: usize) -> bool {
        self.ships[ship].cells().all(|c| self.shot_at(c))
    }

    /// The lengths of the ships still afloat.
    pub fn afloat(&self) -> Vec<usize> {
        (0..self.ships.len())
            .filter(|&k| !self.is_sunk(k))
            .map(|k| self.ships[k].len)
            .collect()
    }

    /// Shoot at a cell; `None` when its content is already known.
    pub fn shoot(&mut self, cell: Cell) -> Option<Shot> {
        if self.seen(cell) != Seen::Unknown {
            return None;
        }
        self.shots[cell.0][cell.1] = true;
        Some(match self.ship_at(cell) {
            None => Shot::Water,
            Some(k) if self.is_sunk(k) => Shot::Sunk,
            Some(_) => Shot::Hit,
        })
    }

    /// What the other player knows of a cell. Ships never touch, so the
    /// cells round a sunk one are water without a shot.
    pub fn seen(&self, cell: Cell) -> Seen {
        match (self.shot_at(cell), self.ship_at(cell)) {
            (true, None) => Seen::Water,
            (true, Some(k)) if self.is_sunk(k) => Seen::Sunk,
            (true, Some(_)) => Seen::Hit,
            (false, _) => {
                let beside = self
                    .ships
                    .iter()
                    .enumerate()
                    .any(|(k, s)| s.cells().any(|c| near(c, cell)) && self.is_sunk(k));
                if beside { Seen::Water } else { Seen::Unknown }
            }
        }
    }
}

/// Where the marmot shoots: it counts the ways the ships still afloat can
/// lie over each unknown cell and takes the cell with the most. With an
/// open hit only the ways through a hit count. Every fourth shot into the
/// blue is a guess, so it can be beaten.
pub fn marmot_aims(seen: impl Fn(Cell) -> Seen, afloat: &[usize], rng: &mut Rng) -> Option<Cell> {
    let unknown: Vec<Cell> = (0..N)
        .flat_map(|c| (0..N).map(move |r| (c, r)))
        .filter(|&c| seen(c) == Seen::Unknown)
        .collect();
    let hunting = (0..N).any(|c| (0..N).any(|r| seen((c, r)) == Seen::Hit));
    if !hunting && rng.below(4) == 0 && !unknown.is_empty() {
        return Some(unknown[rng.below(unknown.len())]);
    }
    let mut ways = [[0usize; N]; N];
    for &len in afloat {
        for down in [false, true] {
            for c in 0..N {
                for r in 0..N {
                    let s = Ship {
                        at: (c, r),
                        len,
                        down,
                    };
                    if !s.inside()
                        || s.cells()
                            .any(|x| matches!(seen(x), Seen::Water | Seen::Sunk))
                    {
                        continue;
                    }
                    let hits = s.cells().filter(|&x| seen(x) == Seen::Hit).count();
                    if hunting && hits == 0 {
                        continue;
                    }
                    for (a, b) in s.cells() {
                        // a way through two hits beats every way through one
                        ways[a][b] += 100usize.pow(hits.min(4) as u32);
                    }
                }
            }
        }
    }
    let best = unknown.iter().map(|&(c, r)| ways[c][r]).max()?;
    let top: Vec<Cell> = unknown
        .into_iter()
        .filter(|&(c, r)| ways[c][r] == best)
        .collect();
    Some(top[rng.below(top.len())])
}

/// Whose turn it is, and how the game ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// You move and turn your ships.
    Setup,
    You,
    Marmot,
    Won,
    Lost,
}

/// The last shot, for the picture and the marmot's words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Last {
    /// The marmot shot, at your sea.
    pub by_marmot: bool,
    pub cell: Cell,
    pub shot: Shot,
    pub at: f64,
}

/// How long the marmot aims, in seconds.
pub const AIM_S: f64 = 1.1;

pub struct Game {
    pub yours: Fleet,
    pub marmots: Fleet,
    pub phase: Phase,
    pub last: Option<Last>,
    /// Your shots so far.
    pub shots: u32,
    /// When the marmot shoots next.
    marmot_at: f64,
    rng: Rng,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            yours: Fleet::random(&mut rng),
            marmots: Fleet::random(&mut rng),
            phase: Phase::Setup,
            last: None,
            shots: 0,
            marmot_at: 0.0,
            rng,
        }
    }

    /// Another place for each of your ships.
    pub fn shuffle(&mut self) {
        if self.phase == Phase::Setup {
            self.yours = Fleet::random(&mut self.rng);
        }
    }

    /// Put one of your ships elsewhere while you set up; `false` when it
    /// does not fit there.
    pub fn place(&mut self, ship: usize, to: Ship) -> bool {
        let ok = self.phase == Phase::Setup
            && self.yours.ships.get(ship).is_some_and(|s| s.len == to.len)
            && self.yours.fits(to, Some(ship));
        if ok {
            self.yours.ships[ship] = to;
        }
        ok
    }

    /// Turn a ship about its first cell, or shifted back as far as it
    /// needs to stay in the sea.
    pub fn turn(&mut self, ship: usize) -> bool {
        let Some(s) = self.yours.ships.get(ship).copied() else {
            return false;
        };
        (0..s.len).any(|back| {
            let (c, r) = s.at;
            let at = if s.down {
                c.checked_sub(back).map(|c| (c, r))
            } else {
                r.checked_sub(back).map(|r| (c, r))
            };
            at.is_some_and(|at| {
                self.place(
                    ship,
                    Ship {
                        at,
                        len: s.len,
                        down: !s.down,
                    },
                )
            })
        })
    }

    pub fn start(&mut self) {
        if self.phase == Phase::Setup {
            self.phase = Phase::You;
        }
    }

    /// Your shot; `None` when it is not your turn or the cell is known.
    pub fn shoot(&mut self, cell: Cell, now: f64) -> Option<Shot> {
        if self.phase != Phase::You {
            return None;
        }
        let shot = self.marmots.shoot(cell)?;
        self.shots += 1;
        self.last = Some(Last {
            by_marmot: false,
            cell,
            shot,
            at: now,
        });
        if self.marmots.afloat().is_empty() {
            self.phase = Phase::Won;
        } else if shot == Shot::Water {
            self.phase = Phase::Marmot;
            self.marmot_at = now + AIM_S;
        }
        Some(shot)
    }

    /// Let the marmot shoot when it has aimed long enough.
    pub fn tick(&mut self, now: f64) {
        if self.phase != Phase::Marmot || now < self.marmot_at {
            return;
        }
        let afloat = self.yours.afloat();
        let Some(cell) = marmot_aims(|c| self.yours.seen(c), &afloat, &mut self.rng) else {
            self.phase = Phase::You;
            return;
        };
        let Some(shot) = self.yours.shoot(cell) else {
            return;
        };
        self.last = Some(Last {
            by_marmot: true,
            cell,
            shot,
            at: now,
        });
        self.marmot_at = now + AIM_S;
        if self.yours.afloat().is_empty() {
            self.phase = Phase::Lost;
        } else if shot == Shot::Water {
            self.phase = Phase::You;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> impl Iterator<Item = Cell> {
        (0..N).flat_map(|c| (0..N).map(move |r| (c, r)))
    }

    /// Invariant: every random fleet is the full fleet, inside the sea,
    /// no ship touching another (also over a corner), and moving or
    /// turning a ship keeps it so. Breaks if placing stopped checking a
    /// neighbour; `seen` marks the cells round a sunk ship as water and
    /// would then lie.
    #[test]
    fn fleets_are_whole_and_never_touch() {
        let whole = |f: &Fleet| {
            assert_eq!(f.ships.iter().map(|s| s.len).collect::<Vec<_>>(), FLEET);
            for (k, s) in f.ships.iter().enumerate() {
                assert!(s.cells().all(|(c, r)| c < N && r < N), "{s:?}");
                assert!(f.fits(*s, Some(k)), "{s:?} touches");
            }
        };
        for seed in 0..40 {
            let mut g = Game::new(seed);
            whole(&g.yours);
            whole(&g.marmots);
            for k in 0..FLEET.len() {
                g.turn(k);
                let mut s = g.yours.ships[k];
                s.at = (s.at.1, s.at.0);
                g.place(k, s);
            }
            whole(&g.yours);
        }
    }

    /// Invariant: a shot tells water, hit and sunk apart, a hit shoots
    /// again, water passes the turn, a known cell costs nothing, and the
    /// cells round a sunk ship are known. Breaks if a turn passed after a
    /// hit or a shot counted twice; the full games below only see who
    /// wins.
    #[test]
    fn a_hit_shoots_again() {
        let mut g = Game::new(7);
        assert_eq!(g.shoot((0, 0), 0.0), None, "not while setting up");
        g.start();
        let two = g.marmots.ships[9];
        let cells: Vec<Cell> = two.cells().collect();
        assert_eq!(g.shoot(cells[0], 0.0), Some(Shot::Hit));
        assert_eq!(g.shoot(cells[0], 0.0), None);
        assert_eq!((g.phase, g.shots), (Phase::You, 1));
        assert_eq!(g.shoot(cells[1], 0.0), Some(Shot::Sunk));
        assert_eq!(g.marmots.seen(cells[1]), Seen::Sunk);
        let beside: Vec<Cell> = all()
            .filter(|&c| cells.iter().any(|&s| near(s, c)) && !cells.contains(&c))
            .collect();
        assert!(!beside.is_empty());
        assert!(beside.iter().all(|&c| g.marmots.seen(c) == Seen::Water));
        let water = all()
            .find(|&c| g.marmots.ship_at(c).is_none() && g.marmots.seen(c) == Seen::Unknown)
            .unwrap();
        assert_eq!(g.shoot(water, 0.0), Some(Shot::Water));
        assert_eq!(g.phase, Phase::Marmot);
        g.tick(AIM_S / 2.0);
        assert!(!g.last.unwrap().by_marmot, "the marmot still aims");
        g.tick(AIM_S);
        assert!(g.last.unwrap().by_marmot);
    }

    /// Invariant: the marmot sinks every fleet, never shoots at a cell it
    /// knows, and needs fewer shots than there are cells by a wide
    /// margin, yet not so few that nobody can win. Breaks if it looked
    /// for ships where none can lie, or stopped following a hit.
    #[test]
    fn the_marmot_plays_well_and_fair() {
        let mut total = 0;
        for seed in 0..25 {
            let mut rng = Rng::new(seed);
            let mut f = Fleet::random(&mut rng);
            let mut shots = 0;
            while !f.afloat().is_empty() {
                let c = marmot_aims(|c| f.seen(c), &f.afloat(), &mut rng).unwrap();
                assert!(f.shoot(c).is_some(), "seed {seed}: {c:?} was known");
                shots += 1;
            }
            total += shots;
        }
        let mean = total as f64 / 25.0;
        assert!((38.0..62.0).contains(&mean), "{mean} shots on average");
    }
}
