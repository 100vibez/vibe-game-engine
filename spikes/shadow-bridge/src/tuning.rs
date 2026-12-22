//! The numbers that change while playing.

use crate::shade::Rule;

pub struct Tuning {
    pub rule: Rule,
    pub values: [Value; 7],
    pub chosen: usize,
}

#[derive(Clone, Copy)]
pub struct Value {
    name: &'static str,
    now: f32,
    step: f32,
    least: f32,
    most: f32,
}

const fn value(name: &'static str, now: f32, step: f32, least: f32, most: f32) -> Value {
    Value {
        name,
        now,
        step,
        least,
        most,
    }
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            rule: Rule::Lid,
            values: [
                value("still before solid (s)", 0.4, 0.1, 0.0, 3.0),
                value("stays, rule TIME (s)", 4.0, 0.5, 0.0, 20.0),
                value("reach (m)", 12.0, 1.0, 2.0, 30.0),
                value("brightness (cd)", 60.0, 10.0, 5.0, 500.0),
                value("hand may move (m)", 0.12, 0.02, 0.03, 1.0),
                value("light height (m)", 1.5, 0.05, 1.2, 2.2),
                value("walk (m/s)", 2.6, 0.2, 1.0, 6.0),
            ],
            chosen: 0,
        }
    }
}

impl Tuning {
    pub fn settle(&self) -> f32 {
        self.values[0].now
    }
    pub fn stay(&self) -> f32 {
        self.values[1].now
    }
    pub fn reach(&self) -> f32 {
        self.values[2].now
    }
    pub fn brightness(&self) -> f32 {
        self.values[3].now
    }
    pub fn slack(&self) -> f32 {
        self.values[4].now
    }
    pub fn height(&self) -> f32 {
        self.values[5].now
    }
    pub fn walk(&self) -> f32 {
        self.values[6].now
    }

    pub fn choose(&mut self, by: usize) {
        self.chosen = (self.chosen + by) % self.values.len();
    }

    pub fn change(&mut self, steps: f32) {
        let value = &mut self.values[self.chosen];
        value.now = (value.now + steps * value.step).clamp(value.least, value.most);
    }

    pub fn text(&self) -> String {
        let rule = match self.rule {
            Rule::Lid => "LID: a closed lid keeps the shadow",
            Rule::Time => "TIME: the shadow stays, then fades",
        };
        let mut text = format!("T  rule {rule}\nUp/Down choose, Left/Right change, H hide\n");
        for (i, value) in self.values.iter().enumerate() {
            let mark = if i == self.chosen { ">" } else { "  " };
            text += &format!("{mark} {}: {:.2}\n", value.name, value.now);
        }
        text
    }
}
