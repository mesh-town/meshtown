//! Where the report comes from, and the one place for a transfer.

use std::sync::{Arc, Mutex, OnceLock};

use tokio::sync::{mpsc, OwnedSemaphorePermit, Semaphore};

use crate::transport::net::BoxFuture;

/// Starts a report and gives its parts; `None` when there is no log to give.
pub(crate) type ReportFn =
    Arc<dyn Fn() -> BoxFuture<'static, Option<mpsc::Receiver<String>>> + Send + Sync>;

#[derive(Clone)]
pub(crate) struct ReportSource {
    report: Arc<Mutex<Option<ReportFn>>>,
    place: Arc<Semaphore>,
}

impl ReportSource {
    /// A source without a report function yet.
    pub(crate) fn new() -> ReportSource {
        ReportSource {
            report: Arc::default(),
            place: Arc::new(Semaphore::new(1)),
        }
    }

    /// The source of this process. The page puts its report here; every town of the process shares the one place.
    pub(crate) fn process() -> ReportSource {
        static PROCESS: OnceLock<ReportSource> = OnceLock::new();
        PROCESS.get_or_init(ReportSource::new).clone()
    }

    pub(crate) fn set(&self, report: ReportFn) {
        *self.report.lock().unwrap_or_else(|e| e.into_inner()) = Some(report);
    }

    /// The place for one transfer, free again when the permit is dropped. `None` while another one runs.
    pub(crate) fn take_place(&self) -> Option<OwnedSemaphorePermit> {
        self.place.clone().try_acquire_owned().ok()
    }

    pub(crate) async fn report(&self) -> Option<mpsc::Receiver<String>> {
        let report = self
            .report
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        report?().await
    }
}
