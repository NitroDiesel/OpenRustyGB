#![forbid(unsafe_code)]

use std::fmt;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, channel, sync_channel};
use std::thread::{self, JoinHandle};

use openrustygb_domain::{ControllerRef, Rgb8};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct OperationId(u64);

impl OperationId {
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CommandOutcome {
    Applied {
        operation: OperationId,
    },
    Superseded {
        operation: OperationId,
        by: OperationId,
    },
    Failed {
        operation: OperationId,
        error: String,
    },
}

#[derive(Debug)]
pub struct CommandTicket {
    operation: OperationId,
    completion: Receiver<CommandOutcome>,
}

impl CommandTicket {
    #[must_use]
    pub const fn operation(&self) -> OperationId {
        self.operation
    }

    /// Waits for the controller actor to finish or supersede this operation.
    ///
    /// # Errors
    ///
    /// Returns [`WaitError`] if the actor exits without reporting an outcome.
    pub fn wait(self) -> Result<CommandOutcome, WaitError> {
        self.completion.recv().map_err(|_| WaitError)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WaitError;

impl fmt::Display for WaitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("controller actor closed before reporting command completion")
    }
}

impl std::error::Error for WaitError {}

#[derive(Debug)]
pub struct StartError(std::io::Error);

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "could not start controller actor: {}", self.0)
    }
}

impl std::error::Error for StartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubmitError {
    StaleController,
    QueueFull,
    ControllerClosed,
}

impl fmt::Display for SubmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaleController => f.write_str("controller reference is stale"),
            Self::QueueFull => f.write_str("controller command queue is full"),
            Self::ControllerClosed => f.write_str("controller is closed"),
        }
    }
}

impl std::error::Error for SubmitError {}

pub trait ControllerBackend: Send + 'static {
    type Barrier: Send + 'static;
    type Error: std::error::Error + Send + Sync + 'static;

    /// Applies the latest pending coalescible whole-device color.
    ///
    /// # Errors
    ///
    /// Returns the backend error when the device operation fails.
    fn apply_whole_color(&mut self, color: Rgb8) -> Result<(), Self::Error>;

    /// Applies a non-coalescible command after all preceding colors complete.
    ///
    /// # Errors
    ///
    /// Returns the backend error when the barrier operation fails.
    fn apply_barrier(&mut self, barrier: Self::Barrier) -> Result<(), Self::Error>;

    /// Stops the backend before the actor releases its transport.
    ///
    /// # Errors
    ///
    /// Returns the backend error when teardown cannot complete cleanly.
    fn shutdown(&mut self) -> Result<(), Self::Error>;
}

#[derive(Debug)]
enum Operation<B> {
    WholeColor(Rgb8),
    Barrier(B),
}

#[derive(Debug)]
struct Envelope<B> {
    id: OperationId,
    operation: Operation<B>,
    completion: std::sync::mpsc::Sender<CommandOutcome>,
}

/// Failure while retiring an actor after closing its queue.
#[derive(Debug)]
pub enum ShutdownError<E> {
    WorkerPanicked,
    Backend(E),
}

impl<E: fmt::Display> fmt::Display for ShutdownError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorkerPanicked => f.write_str("controller worker panicked"),
            Self::Backend(error) => write!(f, "controller shutdown failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ShutdownError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Backend(error) => Some(error),
            Self::WorkerPanicked => None,
        }
    }
}

#[derive(Debug)]
pub struct ControllerActor<B: ControllerBackend> {
    target: ControllerRef,
    next_operation: Mutex<u64>,
    ingress: SyncSender<Envelope<B::Barrier>>,
    worker: JoinHandle<Result<(), B::Error>>,
}

impl<B: ControllerBackend> ControllerActor<B> {
    /// Starts a bounded, single-writer controller actor.
    ///
    /// # Errors
    ///
    /// Returns [`StartError`] if the operating system cannot create the worker thread.
    pub fn start(
        target: ControllerRef,
        backend: B,
        queue_capacity: usize,
    ) -> Result<Self, StartError> {
        let capacity = queue_capacity.max(1);
        let (ingress, receiver) = sync_channel(capacity);
        let worker = thread::Builder::new()
            .name(format!("controller-actor-{:?}", target.id))
            .spawn(move || run_actor(backend, &receiver, capacity))
            .map_err(StartError)?;
        Ok(Self {
            target,
            next_operation: Mutex::new(1),
            ingress,
            worker,
        })
    }

    /// Submits a coalescible whole-device color command.
    ///
    /// # Errors
    ///
    /// Returns [`SubmitError`] for a stale target, full queue, or retired actor.
    pub fn submit_whole_color(
        &self,
        target: ControllerRef,
        color: Rgb8,
    ) -> Result<CommandTicket, SubmitError> {
        self.submit(target, Operation::WholeColor(color))
    }

    /// Submits a non-coalescible barrier command.
    ///
    /// # Errors
    ///
    /// Returns [`SubmitError`] for a stale target, full queue, or retired actor.
    pub fn submit_barrier(
        &self,
        target: ControllerRef,
        barrier: B::Barrier,
    ) -> Result<CommandTicket, SubmitError> {
        self.submit(target, Operation::Barrier(barrier))
    }

    fn submit(
        &self,
        target: ControllerRef,
        operation: Operation<B::Barrier>,
    ) -> Result<CommandTicket, SubmitError> {
        if target != self.target {
            return Err(SubmitError::StaleController);
        }
        let (completion, receiver) = channel();
        // Assign the sequence number and enqueue under the same lock so that
        // concurrent submitters cannot reverse the order of accepted tickets.
        let mut next = self
            .next_operation
            .lock()
            .map_err(|_| SubmitError::ControllerClosed)?;
        let id = OperationId(*next);
        let envelope = Envelope {
            id,
            operation,
            completion,
        };
        let result = self.ingress.try_send(envelope);
        if result.is_ok() {
            *next += 1;
        }
        // A rejected barrier's destructor can call user code.
        drop(next);
        result.map_err(|error| match error {
            TrySendError::Full(_) => SubmitError::QueueFull,
            TrySendError::Disconnected(_) => SubmitError::ControllerClosed,
        })?;
        Ok(CommandTicket {
            operation: id,
            completion: receiver,
        })
    }

    /// Closes admission, drains accepted commands, stops the backend, and joins its worker.
    ///
    /// # Errors
    ///
    /// Returns the backend teardown error or reports a panicked worker.
    pub fn shutdown(self) -> Result<(), ShutdownError<B::Error>> {
        // Disconnecting the only sender leaves accepted commands readable
        // until the worker drains the queue.
        drop(self.ingress);
        self.worker
            .join()
            .map_err(|_| ShutdownError::WorkerPanicked)?
            .map_err(ShutdownError::Backend)
    }
}

fn run_actor<B: ControllerBackend>(
    mut backend: B,
    receiver: &Receiver<Envelope<B::Barrier>>,
    capacity: usize,
) -> Result<(), B::Error> {
    while let Ok(first) = receiver.recv() {
        // Bound coalescing even if producers constantly refill the queue.
        let batch = std::iter::once(first)
            .chain(receiver.try_iter())
            .take(capacity);
        process_batch(&mut backend, batch);
    }
    backend.shutdown()
}

fn process_batch<B: ControllerBackend>(
    backend: &mut B,
    batch: impl Iterator<Item = Envelope<B::Barrier>>,
) {
    let mut batch = batch.peekable();
    while let Some(mut envelope) = batch.next() {
        if matches!(envelope.operation, Operation::WholeColor(_)) {
            while let Some(next) =
                batch.next_if(|next| matches!(next.operation, Operation::WholeColor(_)))
            {
                let _ = envelope.completion.send(CommandOutcome::Superseded {
                    operation: envelope.id,
                    by: next.id,
                });
                envelope = next;
            }
        }
        apply(backend, envelope);
    }
}

fn apply<B: ControllerBackend>(backend: &mut B, envelope: Envelope<B::Barrier>) {
    let result = match envelope.operation {
        Operation::WholeColor(color) => backend.apply_whole_color(color),
        Operation::Barrier(barrier) => backend.apply_barrier(barrier),
    };
    let outcome = match result {
        Ok(()) => CommandOutcome::Applied {
            operation: envelope.id,
        },
        Err(error) => CommandOutcome::Failed {
            operation: envelope.id,
            error: error.to_string(),
        },
    };
    let _ = envelope.completion.send(outcome);
}

#[cfg(test)]
mod tests {
    use std::num::{NonZeroU32, NonZeroU64};
    use std::sync::{Arc, Mutex};

    use openrustygb_domain::{ControllerId, Incarnation};

    use super::*;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Barrier {
        Save,
        Mark(usize),
    }

    #[derive(Debug)]
    struct FakeBackend {
        log: Arc<Mutex<Vec<String>>>,
        fail_shutdown: bool,
    }

    impl ControllerBackend for FakeBackend {
        type Barrier = Barrier;
        type Error = std::io::Error;

        fn apply_whole_color(&mut self, color: Rgb8) -> Result<(), Self::Error> {
            self.log.lock().unwrap().push(format!("color:{}", color.r));
            Ok(())
        }

        fn apply_barrier(&mut self, barrier: Self::Barrier) -> Result<(), Self::Error> {
            self.log.lock().unwrap().push(format!("{barrier:?}"));
            Ok(())
        }

        fn shutdown(&mut self) -> Result<(), Self::Error> {
            self.log.lock().unwrap().push("shutdown".into());
            if self.fail_shutdown {
                return Err(std::io::Error::other("release failed"));
            }
            Ok(())
        }
    }

    fn reference(incarnation: u32) -> ControllerRef {
        ControllerRef {
            id: ControllerId::new(NonZeroU64::new(7).unwrap()),
            incarnation: Incarnation::new(NonZeroU32::new(incarnation).unwrap()),
        }
    }

    #[test]
    fn rejects_a_stale_incarnation_before_enqueue() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let actor = ControllerActor::start(
            reference(2),
            FakeBackend {
                log,
                fail_shutdown: false,
            },
            8,
        )
        .unwrap();
        assert!(matches!(
            actor.submit_whole_color(reference(1), Rgb8::new(1, 2, 3)),
            Err(SubmitError::StaleController)
        ));
        actor.shutdown().unwrap();
    }

    #[test]
    fn concurrent_tickets_follow_the_order_seen_by_the_backend() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let backend = FakeBackend {
            log: Arc::clone(&log),
            fail_shutdown: false,
        };
        let actor = ControllerActor::start(reference(1), backend, 128).unwrap();
        let mut tickets = thread::scope(|scope| {
            let workers: Vec<_> = (0..4)
                .map(|producer| {
                    let actor = &actor;
                    scope.spawn(move || {
                        (0..32)
                            .map(|index| {
                                let mark = Barrier::Mark(producer * 32 + index);
                                let ticket = actor.submit_barrier(reference(1), mark).unwrap();
                                (ticket.operation().get(), format!("{mark:?}"))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().unwrap())
                .collect::<Vec<_>>()
        });
        actor.shutdown().unwrap();
        tickets.sort_unstable_by_key(|(id, _)| *id);
        let mut expected: Vec<_> = tickets.into_iter().map(|(_, mark)| mark).collect();
        expected.push("shutdown".into());
        assert_eq!(*log.lock().unwrap(), expected);
    }

    #[test]
    fn shutdown_drains_accepted_work_and_propagates_teardown_failure() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let backend = FakeBackend {
            log: Arc::clone(&log),
            fail_shutdown: true,
        };
        let actor = ControllerActor::start(reference(1), backend, 1).unwrap();
        let ticket = actor.submit_barrier(reference(1), Barrier::Save).unwrap();
        assert!(
            matches!(actor.shutdown(), Err(ShutdownError::Backend(error)) if error.to_string() == "release failed")
        );
        assert!(matches!(
            ticket.wait().unwrap(),
            CommandOutcome::Applied { .. }
        ));
        assert_eq!(*log.lock().unwrap(), ["Save", "shutdown"]);
    }

    #[test]
    fn barriers_preserve_hardware_order_and_shutdown_joins_backend() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let actor = ControllerActor::start(
            reference(1),
            FakeBackend {
                log: Arc::clone(&log),
                fail_shutdown: false,
            },
            8,
        )
        .unwrap();

        let first = actor
            .submit_whole_color(reference(1), Rgb8::new(10, 0, 0))
            .unwrap();
        let save = actor.submit_barrier(reference(1), Barrier::Save).unwrap();
        let last = actor
            .submit_whole_color(reference(1), Rgb8::new(20, 0, 0))
            .unwrap();
        assert!(matches!(
            first.wait().unwrap(),
            CommandOutcome::Applied { .. }
        ));
        assert!(matches!(
            save.wait().unwrap(),
            CommandOutcome::Applied { .. }
        ));
        assert!(matches!(
            last.wait().unwrap(),
            CommandOutcome::Applied { .. }
        ));
        actor.shutdown().unwrap();

        assert_eq!(
            *log.lock().unwrap(),
            ["color:10", "Save", "color:20", "shutdown"]
        );
    }

    #[test]
    fn adjacent_whole_colors_coalesce_and_report_supersession() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut backend = FakeBackend {
            log: Arc::clone(&log),
            fail_shutdown: false,
        };
        let (first_sender, first_receiver) = channel();
        let (last_sender, last_receiver) = channel();
        let batch = [
            Envelope {
                id: OperationId(1),
                operation: Operation::WholeColor(Rgb8::new(10, 0, 0)),
                completion: first_sender,
            },
            Envelope {
                id: OperationId(2),
                operation: Operation::WholeColor(Rgb8::new(20, 0, 0)),
                completion: last_sender,
            },
        ];

        process_batch(&mut backend, batch.into_iter());
        assert_eq!(
            first_receiver.recv().unwrap(),
            CommandOutcome::Superseded {
                operation: OperationId(1),
                by: OperationId(2),
            }
        );
        assert_eq!(
            last_receiver.recv().unwrap(),
            CommandOutcome::Applied {
                operation: OperationId(2),
            }
        );
        assert_eq!(*log.lock().unwrap(), ["color:20"]);
    }
}
