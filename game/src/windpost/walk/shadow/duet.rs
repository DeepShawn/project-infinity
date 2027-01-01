//! An asynchronous challenge and optional reply. The sender only supplies
//! the ink and the two routes. Derive walls, meetings, hints and success
//! from the same simulation used for local play.
use super::{Chase, LIMIT, Map, Trail};
use inf_core::save::{FORMAT, Kind, Save, tag};
use inf_physics::ink::PAGE;

pub const KEY: &[u8; 4] = b"DUET";
const START: usize = 3 + PAGE / 4;

pub struct Duet {
    pub map: Map,
    pub game: Chase,
    pub answered: bool,
}

impl Duet {
    /// Version, landing count, reply count, packed ink, red route, white
    /// route. Both start on tile zero, which is implicit. Reversals removed
    /// by the walking controller and earlier attempts stay on this device.
    pub fn post(picture: &[u8], game: &Chase, answer: bool) -> Option<Save> {
        if picture.len() != PAGE || picture.iter().any(|&k| k >= 4) {
            return None;
        }
        if answer && game.next().is_some() {
            return None;
        }
        let red = &game.echo().feet()[1..];
        let white = if answer {
            &game.live()[1..=game.beat()]
        } else {
            &[]
        };
        let mut body = Vec::with_capacity(START + red.len() + white.len());
        body.extend_from_slice(&[1, red.len() as u8, white.len() as u8]);
        for q in picture.chunks_exact(4) {
            body.push(q[0] | q[1] << 2 | q[2] << 4 | q[3] << 6);
        }
        body.extend_from_slice(red);
        body.extend_from_slice(white);
        let mut save = Save::new(Kind::World);
        save.chunks.push((tag(KEY), body));
        // Never export a route that cannot be played against this picture.
        Self::read(&save)?;
        Some(save)
    }

    pub fn read(save: &Save) -> Option<Self> {
        if save.kind != Kind::World || save.version != FORMAT || save.chunks.len() != 1 {
            return None;
        }
        let data = save.raw(KEY)?;
        if data.len() < START || data[0] != 1 {
            return None;
        }
        let (n, m) = (usize::from(data[1]), usize::from(data[2]));
        if n == 0 || n > LIMIT || m > LIMIT || data.len() != START + n + m {
            return None;
        }
        let ink: Vec<_> = data[3..START]
            .iter()
            .flat_map(|&b| [b & 3, (b >> 2) & 3, (b >> 4) & 3, b >> 6])
            .collect();
        let map = Map::new(ink.into_boxed_slice())?;
        let mut trail = Trail::default();
        trail.feet.extend_from_slice(&data[START..START + n]);
        let mut game = Chase::new(&map, &trail)?;
        if m != 0 && !game.read_answer(&data[START + n..]) {
            return None;
        }
        Some(Self {
            map,
            game,
            answered: m != 0,
        })
    }
}

#[cfg(test)]
mod tests;
