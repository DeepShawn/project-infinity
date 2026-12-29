//! A photograph contains a location in the source plane and a shutter,
//! never a claim about which rays reached it. Decode by exposing it again.
use super::{Burn, EPS, Plate, Signal, Source, Task};

const EVENT: u16 = 0xffc0;
const SCALE: f64 = 2048.;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Photograph {
    pub source: Source,
    clock: u16,
}

fn encode(plate: &Plate, t: f64) -> u16 {
    let ordinary = (t * SCALE) as u16;
    let lower = f64::from(ordinary) / SCALE;
    // In the narrow gap just after an arrival a rounded-down clock can
    // erase the winning ray. Keep the last exact event within that tick.
    if let Some(e) = plate
        .echoes()
        .iter()
        .rev()
        .find(|e| e.arrival <= t + EPS && e.arrival + EPS >= lower)
    {
        let i = plate
            .echoes()
            .iter()
            .position(|k| (k.arrival - e.arrival).abs() <= EPS)
            .unwrap();
        return EVENT + i as u16;
    }
    ordinary
}

impl Photograph {
    fn new(plate: &Plate, t: f64) -> Self {
        Self {
            source: plate.sky.source,
            clock: encode(plate, t),
        }
    }
    fn decode(self, plate: &Plate) -> Option<f64> {
        let t = if let Some(i) = self.clock.checked_sub(EVENT) {
            plate.echoes().get(usize::from(i))?.arrival
        } else {
            f64::from(self.clock) / SCALE
        };
        (self.source == plate.sky.source && t <= plate.end() && encode(plate, t) == self.clock)
            .then_some(t)
    }
    fn write(self, bytes: &mut Vec<u8>) {
        let s = self.source;
        bytes.extend([s.span(), s.x() as u8, s.y() as u8]);
        bytes.extend(self.clock.to_le_bytes())
    }
    fn read(bytes: &[u8]) -> Option<Self> {
        let &[span, x, y, lo, hi] = bytes else {
            return None;
        };
        let source = Source::new(span, x as i8, y as i8)?;
        Some(Self {
            source,
            clock: u16::from_le_bytes([lo, hi]),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ledger {
    task: Task,
    current: Photograph,
    // A copy of the last imported course survives edits to the other desk.
    guest: Option<Burn>,
    album: [Option<Photograph>; 5],
}

impl Default for Ledger {
    fn default() -> Self {
        let task = Task::Five;
        let current = Photograph {
            source: task.start(),
            clock: EVENT,
        };
        Self {
            task,
            current,
            guest: None,
            album: [None; 5],
        }
    }
}
impl Ledger {
    fn restore(&self) -> Option<(Plate, f64)> {
        let burn = self.task.vessel().or(self.guest);
        let plate = Plate::expose(self.current.source, Signal::new(burn))?;
        let t = self.current.decode(&plate)?;
        Some((plate, t))
    }
    pub fn count(&self) -> usize {
        self.album.iter().flatten().count()
    }
    pub fn photo(&self, task: Task) -> Option<Photograph> {
        *self.album.get(task as usize)?
    }
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let &[1, m, span, x, y, lo, hi, s, h, mask, ref tail @ ..] = bytes else {
            return None;
        };
        if mask >= 32 || tail.len() != 5 * mask.count_ones() as usize {
            return None;
        }
        let task = *Task::ALL.get(m as usize)?;
        let current = Photograph::read(&[span, x, y, lo, hi])?;
        let guest = match (s, h) {
            (0, 0) => None,
            _ if task == Task::Free => Some(Burn::new(s, h)?),
            _ => return None,
        };
        let mut page = Self {
            task,
            current,
            guest,
            album: [None; 5],
        };
        page.restore()?;
        let mut rows = tail.chunks_exact(5);
        for (i, item) in page.album.iter_mut().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            let goal = Task::ALL[i];
            let frame = Photograph::read(rows.next()?)?;
            let plate = Plate::expose(frame.source, Signal::new(goal.vessel()))?;
            if !plate.qualifies(goal, frame.decode(&plate)?) {
                return None;
            }
            *item = Some(frame);
        }
        Some(page)
    }
    pub fn write(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(10 + 5 * self.count());
        b.extend([1, self.task as u8]);
        self.current.write(&mut b);
        let [s, h] = self
            .guest
            .map_or([0, 0], |burn| [burn.speed(), burn.heading()]);
        b.extend([s, h, 0]);
        for (i, p) in self.album.iter().enumerate() {
            if let Some(p) = p {
                b[9] |= 1 << i;
                p.write(&mut b)
            }
        }
        b
    }
}

pub struct Desk {
    page: Ledger,
    plate: Plate,
    time: f64,
}

impl Desk {
    pub fn open(page: Ledger) -> Self {
        let (plate, time) = page.restore().expect("validated film");
        Self { page, plate, time }
    }
    pub fn page(&self) -> &Ledger {
        &self.page
    }
    pub fn plate(&self) -> &Plate {
        &self.plate
    }
    pub fn source(&self) -> Source {
        self.plate.sky.source
    }
    pub fn task(&self) -> Task {
        self.page.task
    }
    pub fn time(&self) -> f64 {
        self.time
    }
    pub fn seek(&mut self, t: f64) {
        if !t.is_finite() {
            return;
        }
        self.time = t.clamp(0., self.plate.end());
        self.page.current = Photograph::new(&self.plate, self.time)
    }
    pub fn advance(&mut self) {
        self.seek(self.plate.next(self.time))
    }
    pub fn ready(&self) -> bool {
        self.plate.qualifies(self.task(), self.time)
    }
    pub fn record(&mut self) -> bool {
        if !self.ready() {
            return false;
        }
        self.page.album[self.task() as usize] = Some(self.page.current);
        true
    }
    pub fn recall(&mut self) -> bool {
        let Some(photo) = self.page.photo(self.task()) else {
            return false;
        };
        self.page.current = photo;
        (self.plate, self.time) = self.page.restore().expect("validated photograph");
        true
    }
    pub fn select(&mut self, task: Task) {
        self.plate = Plate::expose(task.start(), Signal::new(task.vessel())).unwrap();
        self.page.task = task;
        self.page.guest = None;
        self.seek(0.)
    }
    pub fn shift(&mut self, source: Source) -> bool {
        if self.source() == source {
            return false;
        }
        let Some(plate) = Plate::expose(source, self.plate.signal.clone()) else {
            return false;
        };
        self.plate = plate;
        self.seek(0.);
        true
    }
    pub fn guest(&mut self, burn: Option<Burn>) -> bool {
        if self.task() != Task::Free || self.page.guest == burn {
            return false;
        }
        let Some(plate) = Plate::expose(self.source(), Signal::new(burn)) else {
            return false;
        };
        self.plate = plate;
        self.page.guest = burn;
        self.seek(0.);
        true
    }
}
