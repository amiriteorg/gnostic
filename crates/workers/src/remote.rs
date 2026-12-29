//! A participant in a process of its own, spoken to in lines of JSON. If it dies or stalls, only it is lost.
use gnostic_coupler::*;
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, channel},
    time::Duration,
};

#[derive(Serialize, Deserialize)]
enum Ask {
    Describe,
    Checkpoint,
    Restore(StateRef),
    Propose(Tick),
    Trial(Window, Waveforms),
    Commit(TrialId),
    Observe(StateRef, Probe),
}
#[derive(Serialize, Deserialize)]
enum Answer {
    Spec(ModelSpec),
    State(StateRef),
    Limit(StepLimit),
    Trial(Box<Trial>),
    Sample(Sample),
    Restored,
    Fault(Fault),
}

/// The worker's side: answer until the other end closes.
pub fn serve(mut p: impl Participant, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let answer = match serde_json::from_str(&line?) {
            Ok(Ask::Describe) => Answer::Spec(p.describe()),
            Ok(Ask::Checkpoint) => p.checkpoint().map_or_else(Answer::Fault, Answer::State),
            Ok(Ask::Restore(s)) => p.restore(&s).map_or_else(Answer::Fault, |_| Answer::Restored),
            Ok(Ask::Propose(t)) => Answer::Limit(p.propose_step(t)),
            Ok(Ask::Trial(w, i)) => p.trial(w, &i).map_or_else(Answer::Fault, |t| Answer::Trial(Box::new(t))),
            Ok(Ask::Commit(t)) => p.commit(t).map_or_else(Answer::Fault, Answer::State),
            Ok(Ask::Observe(s, q)) => p.observe(&s, &q).map_or_else(Answer::Fault, Answer::Sample),
            Err(e) => Answer::Fault(Fault::Corrupt(e.to_string())),
        };
        serde_json::to_writer(&mut output, &answer)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
    Ok(())
}

struct Line {
    child: Child,
    to: ChildStdin,
    from: Receiver<String>,
    lost: Option<String>,
}
pub struct Remote {
    line: RefCell<Line>,
    spec: ModelSpec,
    patience: Duration,
}
impl Remote {
    pub fn spawn(mut c: Command, patience: Duration) -> Result<Self, Fault> {
        let gone = |e: std::io::Error| Fault::Crashed(format!("could not start: {e}"));
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(gone)?;
        let (to, out) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let (tx, from) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    return;
                }
            }
        });
        let line = RefCell::new(Line { child, to, from, lost: None });
        let blank = StateRef::of("", 0, &());
        let spec = ModelSpec {
            name: blank.participant,
            revision: 0,
            equations: vec![],
            regime: String::new(),
            spatial_support: String::new(),
            state: vec![],
            ports: vec![],
            losses: vec![],
            omitted: vec![],
            deterministic: false,
            max_step_ticks: 1,
            local_tolerance: 0.0,
            invalidated_by: vec![],
        };
        let mut me = Self { line, spec, patience };
        me.spec = match me.ask(&Ask::Describe)? {
            Answer::Spec(s) => s,
            _ => return Err(odd()),
        };
        Ok(me)
    }
    /// End the process at once, as a crash would.
    pub fn kill(&self) {
        let mut l = self.line.borrow_mut();
        _ = l.child.kill();
        _ = l.child.wait();
    }
    pub fn process(&self) -> u32 {
        self.line.borrow().child.id()
    }
    fn ask(&self, a: &Ask) -> Result<Answer, Fault> {
        let mut l = self.line.borrow_mut();
        if let Some(why) = &l.lost {
            return Err(Fault::Crashed(why.clone()));
        }
        let text = serde_json::to_string(a).map_err(|e| Fault::Corrupt(e.to_string()))?;
        let sent =
            l.to.write_all(text.as_bytes()).and_then(|_| l.to.write_all(b"\n")).and_then(|_| l.to.flush());
        let got = match sent {
            Ok(()) => l.from.recv_timeout(self.patience),
            Err(_) => Err(RecvTimeoutError::Disconnected),
        };
        match got {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(Answer::Fault(f)) => Err(f),
                Ok(a) => Ok(a),
                Err(e) => Err(Fault::Corrupt(format!("the worker's answer cannot be read: {e}"))),
            },
            Err(e) => {
                // A late answer would be taken for the next one, so a stalled worker is ended.
                let why = match e {
                    RecvTimeoutError::Timeout => format!("the worker gave no answer in {:?}", self.patience),
                    RecvTimeoutError::Disconnected => "the worker process ended".into(),
                };
                _ = l.child.kill();
                _ = l.child.wait();
                l.lost = Some(why.clone());
                Err(Fault::Crashed(why))
            }
        }
    }
}
fn odd() -> Fault {
    Fault::Corrupt("the worker answered another question".into())
}
impl Drop for Remote {
    fn drop(&mut self) {
        self.kill();
    }
}
impl Participant for Remote {
    fn describe(&self) -> ModelSpec {
        self.spec.clone()
    }
    fn checkpoint(&self) -> Result<StateRef, Fault> {
        if let Answer::State(s) = self.ask(&Ask::Checkpoint)? { Ok(s) } else { Err(odd()) }
    }
    fn restore(&mut self, s: &StateRef) -> Result<(), Fault> {
        if let Answer::Restored = self.ask(&Ask::Restore(s.clone()))? { Ok(()) } else { Err(odd()) }
    }
    fn propose_step(&self, now: Tick) -> StepLimit {
        match self.ask(&Ask::Propose(now)) {
            Ok(Answer::Limit(l)) => l,
            // The next trial reports the loss.
            _ => StepLimit { until: now + 1 },
        }
    }
    fn trial(&mut self, w: Window, i: &Waveforms) -> Result<Trial, Fault> {
        if let Answer::Trial(t) = self.ask(&Ask::Trial(w, i.clone()))? { Ok(*t) } else { Err(odd()) }
    }
    fn commit(&mut self, t: TrialId) -> Result<StateRef, Fault> {
        if let Answer::State(s) = self.ask(&Ask::Commit(t))? { Ok(s) } else { Err(odd()) }
    }
    fn observe(&self, s: &StateRef, q: &Probe) -> Result<Sample, Fault> {
        if let Answer::Sample(v) = self.ask(&Ask::Observe(s.clone(), q.clone()))? {
            Ok(v)
        } else {
            Err(odd())
        }
    }
}
