//! The interrupts of an FSP project: one pending job per source, taken by priority (RA6E1 NVIC: 4 bits, no
//! sub-priority). A job runs as a context of the runtime (`src/runtime.js`), which asks here which one is next.

use super::lpm::Mode;
use super::*;

pub struct Job {
    id: u32,
    /// The order the job came in (among the same priority the earlier one is taken first).
    order: u32,
    pub irq: Rc<str>,
    pub priority: f64,
    pub isr: Rc<str>,
    pub key: Rc<str>,
    run: NativeJob,
}
struct Active {
    id: u32,
    priority: f64,
    run: Option<NativeJob>,
}
#[derive(Default)]
pub struct Irq {
    pending: RefCell<Vec<Job>>,
    active: RefCell<Vec<Active>>,
    count: Cell<u32>,
    /// How many interrupts were taken, and the core's event register (WFE).
    pub taken: Cell<u32>,
    pub event: Cell<bool>,
}
impl Irq {
    /// The priority that runs now: below every interrupt in the program, above all of them with interrupts disabled.
    fn running(&self, m: &Machine) -> f64 {
        if !m.interrupts_enabled.get() {
            return -1.0;
        }
        self.level()
    }
    pub fn level(&self) -> f64 {
        let active = self.active.borrow();
        active
            .iter()
            .map(|a| a.priority)
            .fold(f64::INFINITY, f64::min)
    }
    /// Whether a job waits above a priority.
    pub fn waits_above(&self, priority: f64) -> bool {
        self.pending.borrow().iter().any(|j| j.priority < priority)
    }
    pub fn preempts(&self, m: &Machine) -> bool {
        m.atomic.get() == 0.0 && self.waits_above(self.running(m))
    }
    /// A number no job and no transfer had before.
    pub fn number(&self) -> u32 {
        let n = self.count.get().wrapping_add(1);
        self.count.set(n);
        n
    }
    pub fn drop_jobs(&self, prefix: &str) {
        self.pending
            .borrow_mut()
            .retain(|j| !j.key.starts_with(prefix));
    }
    pub fn waiting(&self, prefix: &str) -> Vec<Rc<str>> {
        let pending = self.pending.borrow();
        let there = pending.iter().filter(|j| j.key.starts_with(prefix));
        there.map(|j| j.key.clone()).collect()
    }
    /// The jobs of these keys are taken in this order (among the places they have).
    pub fn arrange(&self, keys: &[&str]) {
        let mut pending = self.pending.borrow_mut();
        let mut orders: Vec<u32> = pending
            .iter()
            .filter(|j| keys.contains(&&*j.key))
            .map(|j| j.order)
            .collect();
        orders.sort_unstable();
        for (key, order) in keys.iter().zip(orders) {
            if let Some(job) = pending.iter_mut().find(|j| &*j.key == *key) {
                job.order = order;
            }
        }
    }
    /// The job to run next among those up to number `last` (those that were there when the poll began): it is taken
    /// out and is active until `leave`.
    pub fn next(&self, m: &Machine, last: u32) -> Option<(u32, Rc<str>, Rc<str>)> {
        let running = self.running(m);
        let mut pending = self.pending.borrow_mut();
        let ready = |j: &&Job| j.id <= last && j.priority < running;
        let before = |a: &&Job, b: &&Job| {
            a.priority
                .total_cmp(&b.priority)
                .then(a.order.cmp(&b.order))
        };
        let id = pending.iter().filter(ready).min_by(before)?.id;
        let at = pending.iter().position(|j| j.id == id)?;
        let job = pending.remove(at);
        self.active.borrow_mut().push(Active {
            id,
            priority: job.priority,
            run: Some(job.run),
        });
        self.taken.set(self.taken.get().wrapping_add(1));
        self.event.set(true);
        Some((id, job.irq, job.isr))
    }
    pub fn last(&self) -> u32 {
        self.count.get()
    }
    /// What an active job runs.
    pub fn serve(&self, m: &Rc<Machine>, id: u32) -> Option<Run<Value>> {
        let run = {
            let mut active = self.active.borrow_mut();
            active.iter_mut().rev().find(|a| a.id == id)?.run.take()?
        };
        Some(run(m))
    }
    pub fn leave(&self, id: u32) {
        let mut active = self.active.borrow_mut();
        if let Some(at) = active.iter().rposition(|a| a.id == id) {
            active.remove(at);
        }
    }
}
impl Fsp {
    /// Puts the interrupt `irq` into the queue at a priority: `isr` is its name, `run` what it does. A job with a `key`
    /// that waits already is not put twice.
    pub fn queue(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        irq: &str,
        priority: f64,
        isr: &str,
        key: &str,
        run: NativeJob,
    ) -> R<()> {
        let id = self.irq.number();
        self.put(
            m,
            Job {
                id,
                order: id,
                irq: Rc::from(irq),
                priority,
                isr: Rc::from(isr),
                key: Rc::from(key),
                run,
            },
        )
    }
    fn put(self: &Rc<Self>, m: &Rc<Machine>, job: Job) -> R<()> {
        // A low power mode (low_power): Deep Software Standby keeps every request from the core; Software Standby lets
        // the WUPEN sources through, keeps the requests of the stopped modules for the wake-up and does not see the
        // other IRQ pins; the first request that gets through ends the mode.
        let mut deferred = Vec::new();
        if let Some((mode, priority)) = self.lpm.now() {
            if mode == Mode::Deep {
                return Ok(());
            }
            if mode == Mode::Standby && !self.lpm.wakes(&job.irq, &job.key) {
                if !job.irq.starts_with("ICU_IRQ") {
                    self.lpm.defer(job);
                }
                return Ok(());
            }
            // (entered from an interrupt callback: a request that does not preempt the callback waits, the core sleeps
            // on)
            if job.priority < priority {
                deferred = self.lpm_wake(m, &job.irq)?;
            }
        }
        let there = self.irq.pending.borrow().iter().any(|j| j.key == job.key);
        if !there {
            let mut job = job;
            job.id = self.irq.number();
            job.order = job.id;
            let many = {
                let mut pending = self.irq.pending.borrow_mut();
                pending.push(job);
                pending.len() > 256
            };
            if many {
                return fail("FSP 인터럽트 대기열 한도를 넘었습니다.");
            }
            // The runtime looks at the queue at this instant.
            m.native_event(m.micro_time.get() / 1000.0, Rc::new(|_| Ok(())))?;
        }
        for job in deferred {
            self.put(m, job)?;
        }
        Ok(())
    }
    /// A job that calls a user callback with its argument structure.
    #[allow(clippy::too_many_arguments)]
    pub fn queue_callback(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        irq: &str,
        priority: f64,
        isr: &str,
        key: &str,
        name: Rc<str>,
        ty: &'static str,
        fields: Vec<(&'static str, Value)>,
    ) -> R<()> {
        let run: NativeJob = Rc::new(move |m| {
            let (m, name, fields) = (m.clone(), name.clone(), fields.clone());
            Box::pin(async move {
                callback(&m, &name, ty, fields)
                    .await
                    .map(|()| Value::Undefined)
            })
        });
        self.queue(m, irq, priority, isr, key, run)
    }
}
