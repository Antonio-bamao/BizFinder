use std::future::Future;
use std::sync::{Arc, Mutex};

use bizfinder_core::domain::{PlaceRef, StageError};
use bizfinder_core::pipeline::rate_limit::{
    InteractionAction, InteractionDelayer, NoInteractionDelayer,
};
use bizfinder_core::pipeline::results::{
    scroll_results_with_rate_limit_and_driver, ResultListDriver, ResultListSnapshot,
    ScrollResultsOptions,
};

#[tokio::test]
async fn scroll_results_stops_when_target_count_is_reached() {
    let driver = ScriptedResultList::new(vec![
        Ok(snapshot(100, vec![place(0), place(1)])),
        Ok(snapshot(220, vec![place(0), place(1), place(2), place(3)])),
    ]);
    let options = ScrollResultsOptions {
        target_count: 3,
        max_stable_rounds: 2,
        max_scroll_rounds: 10,
    };

    let results =
        scroll_results_with_rate_limit_and_driver(&driver, options, &NoInteractionDelayer)
            .await
            .expect("scroll results");

    assert_eq!(results.len(), 3);
    assert_eq!(results[2].title, "Place 2");
    assert_eq!(*driver.scrolls.lock().expect("scrolls"), 1);
}

#[tokio::test]
async fn scroll_results_waits_before_each_page_turn_when_rate_limited() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let driver = ScriptedResultList {
        events: events.clone(),
        ..ScriptedResultList::new(vec![
            Ok(snapshot(100, vec![place(0), place(1)])),
            Ok(snapshot(220, vec![place(0), place(1), place(2)])),
        ])
    };
    let delayer = RecordingDelayer {
        events: events.clone(),
    };
    let options = ScrollResultsOptions {
        target_count: 3,
        max_stable_rounds: 2,
        max_scroll_rounds: 10,
    };

    let results = scroll_results_with_rate_limit_and_driver(&driver, options, &delayer)
        .await
        .expect("scroll results");

    assert_eq!(results.len(), 3);
    assert_eq!(
        events.lock().expect("events").as_slice(),
        ["read", "delay:page_turn", "scroll", "read"]
    );
}

#[tokio::test]
async fn scroll_results_stops_after_consecutive_stable_heights() {
    let driver = ScriptedResultList::new(vec![
        Ok(snapshot(100, vec![place(0), place(1)])),
        Ok(snapshot(180, vec![place(0), place(1), place(2)])),
        Ok(snapshot(180, vec![place(0), place(1), place(2)])),
        Ok(snapshot(180, vec![place(0), place(1), place(2)])),
    ]);
    let options = ScrollResultsOptions {
        target_count: 10,
        max_stable_rounds: 2,
        max_scroll_rounds: 10,
    };

    let results =
        scroll_results_with_rate_limit_and_driver(&driver, options, &NoInteractionDelayer)
            .await
            .expect("scroll results");

    assert_eq!(results.len(), 3);
    assert_eq!(*driver.scrolls.lock().expect("scrolls"), 3);
}

#[tokio::test]
async fn scroll_results_maps_driver_errors_to_navigation_stage_error() {
    let driver = ScriptedResultList::new(vec![Err("feed selector missing".to_string())]);
    let options = ScrollResultsOptions {
        target_count: 10,
        max_stable_rounds: 2,
        max_scroll_rounds: 10,
    };

    let error = scroll_results_with_rate_limit_and_driver(&driver, options, &NoInteractionDelayer)
        .await
        .expect_err("driver should fail");

    assert!(matches!(error, StageError::Navigation(_)));
    assert_eq!(error.kind(), "navigation");
}

fn place(index: usize) -> PlaceRef {
    PlaceRef {
        index,
        title: format!("Place {index}"),
        detail_url: format!("https://www.google.com/maps/place/{index}"),
    }
}

fn snapshot(scroll_height: u64, places: Vec<PlaceRef>) -> ResultListSnapshot {
    ResultListSnapshot {
        scroll_height,
        places,
    }
}

#[derive(Clone)]
struct ScriptedResultList {
    snapshots: Arc<Mutex<Vec<Result<ResultListSnapshot, String>>>>,
    last_snapshot: Arc<Mutex<ResultListSnapshot>>,
    scrolls: Arc<Mutex<usize>>,
    events: Arc<Mutex<Vec<String>>>,
}

impl ScriptedResultList {
    fn new(snapshots: Vec<Result<ResultListSnapshot, String>>) -> Self {
        Self {
            snapshots: Arc::new(Mutex::new(snapshots.into_iter().rev().collect())),
            last_snapshot: Arc::new(Mutex::new(snapshot(0, Vec::new()))),
            scrolls: Arc::new(Mutex::new(0)),
            events: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl ResultListDriver for ScriptedResultList {
    fn read_snapshot(&self) -> impl Future<Output = Result<ResultListSnapshot, StageError>> + Send {
        let snapshots = self.snapshots.clone();
        let last_snapshot = self.last_snapshot.clone();
        let events = self.events.clone();

        async move {
            events.lock().expect("events").push("read".to_string());
            let mut snapshots = snapshots.lock().expect("snapshots");
            let next = snapshots
                .pop()
                .unwrap_or_else(|| Ok(last_snapshot.lock().expect("last snapshot").clone()));

            match next {
                Ok(results) => {
                    *last_snapshot.lock().expect("last snapshot") = results.clone();
                    Ok(results)
                }
                Err(message) => Err(StageError::Navigation(message)),
            }
        }
    }

    fn scroll_to_end(&self) -> impl Future<Output = Result<(), StageError>> + Send {
        let scrolls = self.scrolls.clone();
        let events = self.events.clone();

        async move {
            *scrolls.lock().expect("scrolls") += 1;
            events.lock().expect("events").push("scroll".to_string());
            Ok(())
        }
    }
}

struct RecordingDelayer {
    events: Arc<Mutex<Vec<String>>>,
}

impl InteractionDelayer for RecordingDelayer {
    fn wait_before(
        &self,
        action: InteractionAction,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let events = self.events.clone();

        async move {
            events
                .lock()
                .expect("events")
                .push(format!("delay:{}", action.as_str()));
            Ok(())
        }
    }
}
