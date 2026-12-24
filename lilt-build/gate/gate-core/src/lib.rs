//! The engine of Gate: the business logic, in plain Rust. It knows
//! nothing about windows, so it is tested without one.

use bern::CommandError;
use gate_protocol::gate::{self, State};

pub struct GateEngine {
    state: State,
}

impl Default for GateEngine {
    fn default() -> Self {
        Self {
            state: State { count: 0 },
        }
    }
}

impl gate::Commands for GateEngine {
    fn add_one(&mut self) -> Result<(), CommandError> {
        self.state.count += 1;
        Ok(())
    }

    fn reset(&mut self) -> Result<(), CommandError> {
        self.state.count = 0;
        Ok(())
    }
}

impl gate::Engine for GateEngine {
    fn state(&self) -> &State {
        &self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gate::Commands;

    #[test]
    fn the_button_counts_and_reset_starts_over() {
        let mut engine = GateEngine::default();
        engine.add_one().unwrap();
        engine.add_one().unwrap();
        assert_eq!(engine.state.count, 2);
        engine.reset().unwrap();
        assert_eq!(engine.state.count, 0);
    }
}
