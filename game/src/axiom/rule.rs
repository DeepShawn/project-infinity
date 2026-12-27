//! The visual editor is also a compiler front end. Incoming cards contain
//! closed, typed fields only. Even generated programs use a quiet host and a
//! small private instruction allowance.
use super::{Facts, Point};
use inf_core::{
    Codec, DecodeError, Reader, Writer,
    save::{Kind, Save},
};
use inf_script::{Machine, Program, Quiet, Value};

pub const KEY: &[u8; 4] = b"AXIO";
const EDITION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Measure {
    Peak,
    Closest,
    Outer,
    Stars,
}

impl Measure {
    pub const ALL: [Self; 4] = [Self::Peak, Self::Closest, Self::Outer, Self::Stars];
    pub fn name(self) -> &'static str {
        match self {
            Self::Peak => "最远",
            Self::Closest => "最近",
            Self::Outer => "末径",
            Self::Stars => "余星",
        }
    }
    pub fn explain(self) -> &'static str {
        match self {
            Self::Peak => "一年中离原点最远的距离",
            Self::Closest => "一年中两颗星靠得最近的距离",
            Self::Outer => "一年结束时最外面那颗星的距离",
            Self::Stars => "一年结束还剩几颗星",
        }
    }
    pub fn read(self, f: Facts) -> u32 {
        match self {
            Self::Peak => f.peak,
            Self::Closest => f.closest,
            Self::Outer => f.outer,
            Self::Stars => f.stars.into(),
        }
    }
    pub fn unit(self) -> &'static str {
        if self == Self::Stars { "颗" } else { "AU" }
    }
    pub fn show(self, n: u32) -> String {
        if self == Self::Stars {
            n.to_string()
        } else {
            format!("{}.{:03}", n / 1000, n % 1000)
        }
    }
    pub fn step(self) -> u32 {
        match self {
            Self::Stars => 1,
            Self::Closest => 10,
            _ => 50,
        }
    }
    pub fn max(self) -> u8 {
        match self {
            Self::Stars => 3,
            Self::Closest => 100,
            _ => 160,
        }
    }
    pub fn start(self) -> Clause {
        let amount = match self {
            Self::Peak => 30,
            Self::Closest => 20,
            Self::Outer => 24,
            Self::Stars => 3,
        };
        Clause {
            measure: self,
            lower: matches!(self, Self::Closest | Self::Stars),
            amount,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clause {
    pub measure: Measure,
    pub lower: bool,
    pub amount: u8,
}

impl Clause {
    pub fn value(self) -> u32 {
        self.measure.step() * u32::from(self.amount)
    }
    pub fn symbol(self) -> &'static str {
        if self.lower { "≥" } else { "≤" }
    }
    pub fn label(self) -> String {
        format!(
            "{} {} {} {}",
            self.measure.name(),
            self.symbol(),
            self.measure.show(self.value()),
            self.measure.unit()
        )
    }
    pub fn next(&mut self) {
        *self = Measure::ALL[(self.measure as usize + 1) % 4].start();
    }
    pub fn add(&mut self, delta: i32) {
        self.amount = (i32::from(self.amount).saturating_add(delta))
            .clamp(1, self.measure.max() as i32) as u8;
    }
    fn source(self) -> String {
        format!("{} {} {}", self.measure.name(), self.symbol(), self.value())
    }
    fn valid(self) -> bool {
        self.amount > 0 && self.amount <= self.measure.max()
    }
    fn wire(self) -> [u8; 2] {
        [self.measure as u8 + 4 * u8::from(self.lower), self.amount]
    }
    fn read(a: u8, b: u8) -> Option<Self> {
        let c = Self {
            measure: Measure::ALL[(a & 3) as usize],
            lower: a & 4 != 0,
            amount: b,
        };
        (a < 8 && c.valid()).then_some(c)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claim {
    pub a: Clause,
    pub b: Option<(bool, Clause)>,
}

impl Claim {
    pub fn simple(c: Clause) -> Self {
        Self { a: c, b: None }
    }
    pub fn join(self) -> &'static str {
        match self.b {
            Some((true, _)) => "且",
            Some((false, _)) => "或",
            None => "单句",
        }
    }
    pub fn cycle(&mut self) {
        self.b = match self.b {
            None => Some((
                true,
                if self.a.measure == Measure::Stars {
                    Measure::Peak.start()
                } else {
                    Measure::Stars.start()
                },
            )),
            Some((true, c)) => Some((false, c)),
            Some((false, _)) => None,
        };
    }
    pub fn law(self) -> String {
        let mut source = self.a.source();
        if let Some((_, c)) = self.b {
            source.push_str(&format!(" {} {}", self.join(), c.source()));
        }
        format!("律 核对(最远, 最近, 末径, 余星) {{ 返回 {source} }}")
    }
    pub fn compile(self) -> Option<Judge> {
        if !self.a.valid() || self.b.is_some_and(|(_, c)| !c.valid()) {
            return None;
        }
        let program = inf_script::compile(&self.law(), &[]).ok()?;
        Some(Judge(program))
    }
}

pub struct Judge(Program);
impl Judge {
    pub fn evaluate(&self, f: Facts) -> Option<bool> {
        let mut m = Machine::new(&self.0, 0);
        m.gas = 128;
        m.begin(&self.0, &mut Quiet);
        let a = Measure::ALL.map(|k| Value::Num(f64::from(k.read(f))));
        match m.call(&self.0, &["核对"], &a, &mut Quiet)? {
            Value::Bool(b) if m.broken.is_none() => Some(b),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub claim: Claim,
    /// None asks a question. Some suggests a world to try, not its answer.
    pub witness: Option<Point>,
}
impl Codec for Note {
    fn enc(&self, w: &mut Writer) {
        w.u8(EDITION);
        w.u8(self.witness.map_or(255, |p| p.0));
        for v in self.claim.a.wire() {
            w.u8(v)
        }
        if let Some((and, c)) = self.claim.b {
            w.u8(if and { 1 } else { 2 });
            for v in c.wire() {
                w.u8(v)
            }
        } else {
            w.u8(0);
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        let bad = || DecodeError::BadValue("校样不完整");
        if r.u8()? != EDITION {
            return Err(bad());
        }
        let witness = match r.u8()? {
            255 => None,
            i => Some(Point::new(i as usize).ok_or_else(bad)?),
        };
        let a = Clause::read(r.u8()?, r.u8()?).ok_or_else(bad)?;
        let b = match r.u8()? {
            0 => None,
            k @ 1..=2 => Some((k == 1, Clause::read(r.u8()?, r.u8()?).ok_or_else(bad)?)),
            _ => return Err(bad()),
        };
        Ok(Self {
            claim: Claim { a, b },
            witness,
        })
    }
}
impl Note {
    pub fn save(self) -> Save {
        let mut s = Save::new(Kind::World);
        s.put(KEY, &self);
        s
    }
    pub fn read(s: &Save) -> Option<Self> {
        if s.kind != Kind::World || s.chunks.len() != 1 || s.raw(KEY)?.len() > 7 {
            return None;
        }
        let note = s.get::<Self>(KEY).ok()??;
        if s.raw(KEY)? != note.to_bytes() {
            return None;
        }
        note.claim.compile()?;
        Some(note)
    }
}
