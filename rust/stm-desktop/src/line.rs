//! A lock whose holders take turns in the order they asked: two saves run in the order the page sent them.

use std::sync::{Arc, Condvar, Mutex};

#[derive(Default)]
struct Turns {
    given: u64,
    serving: u64,
}
#[derive(Clone, Default)]
pub struct Line(Arc<(Mutex<Turns>, Condvar)>);
/// A place in the line; the next one's turn comes when it is dropped.
pub struct Ticket {
    line: Line,
    number: u64,
}
impl Line {
    pub fn take(&self) -> Ticket {
        let mut turns = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        let number = turns.given;
        turns.given += 1;
        Ticket {
            line: self.clone(),
            number,
        }
    }
}
impl Ticket {
    /// Waits for this ticket's turn.
    pub fn wait(&self) {
        let (turns, changed) = &*self.line.0;
        let mut turns = turns.lock().unwrap_or_else(|e| e.into_inner());
        while turns.serving != self.number {
            turns = changed.wait(turns).unwrap_or_else(|e| e.into_inner());
        }
    }
}
impl Drop for Ticket {
    fn drop(&mut self) {
        self.wait();
        let (turns, changed) = &*self.line.0;
        turns.lock().unwrap_or_else(|e| e.into_inner()).serving += 1;
        changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_come_in_the_order_they_were_asked_for() {
        let (line, seen) = (Line::default(), Mutex::new(Vec::new()));
        let tickets: Vec<Ticket> = (0..20).map(|_| line.take()).collect();
        std::thread::scope(|scope| {
            for (i, ticket) in tickets.into_iter().enumerate().rev() {
                let seen = &seen;
                scope.spawn(move || {
                    ticket.wait();
                    seen.lock().unwrap().push(i);
                });
            }
        });
        assert_eq!(*seen.lock().unwrap(), (0..20).collect::<Vec<_>>());
    }
}
