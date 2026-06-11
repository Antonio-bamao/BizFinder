use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bizfinder_core::domain::{PlaceRef, StageError};
use bizfinder_core::pipeline::detail::{
    open_detail_with_rate_limit_and_driver, DetailPanelDriver, OpenDetailOptions,
};
use bizfinder_core::pipeline::rate_limit::{
    InteractionAction, InteractionDelayer, NoInteractionDelayer,
};

#[tokio::test]
async fn open_detail_clicks_place_and_waits_for_detail_panel() {
    let driver = ScriptedDetailPanel::default();
    let place = place(2);
    let options = OpenDetailOptions {
        detail_timeout: Duration::from_millis(250),
    };

    open_detail_with_rate_limit_and_driver(&driver, &place, options, &NoInteractionDelayer)
        .await
        .expect("open detail");

    assert_eq!(*driver.clicked.lock().expect("clicked"), Some(2));
    assert_eq!(*driver.waits.lock().expect("waits"), 1);
}

#[tokio::test]
async fn open_detail_waits_before_clicking_result_when_rate_limited() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let driver = ScriptedDetailPanel {
        events: events.clone(),
        ..ScriptedDetailPanel::default()
    };
    let delayer = RecordingDelayer {
        events: events.clone(),
    };
    let options = OpenDetailOptions {
        detail_timeout: Duration::from_millis(250),
    };

    open_detail_with_rate_limit_and_driver(&driver, &place(2), options, &delayer)
        .await
        .expect("open detail");

    assert_eq!(
        events.lock().expect("events").as_slice(),
        ["delay:click", "click:2", "wait"]
    );
}

#[tokio::test]
async fn open_detail_returns_navigation_error_when_result_click_fails() {
    let driver = ScriptedDetailPanel {
        click_result: ScriptedOutcome::Navigation("result item vanished"),
        ..ScriptedDetailPanel::default()
    };
    let options = OpenDetailOptions {
        detail_timeout: Duration::from_millis(250),
    };

    let error =
        open_detail_with_rate_limit_and_driver(&driver, &place(0), options, &NoInteractionDelayer)
            .await
            .expect_err("click should fail");

    assert_eq!(error.kind(), "navigation");
    assert_eq!(*driver.waits.lock().expect("waits"), 0);
}

#[tokio::test]
async fn open_detail_returns_timeout_when_detail_panel_does_not_appear() {
    let driver = ScriptedDetailPanel {
        wait_for_detail_panel: ScriptedOutcome::Timeout(
            "detail panel did not appear before timeout",
        ),
        ..ScriptedDetailPanel::default()
    };
    let options = OpenDetailOptions {
        detail_timeout: Duration::from_millis(250),
    };

    let error =
        open_detail_with_rate_limit_and_driver(&driver, &place(1), options, &NoInteractionDelayer)
            .await
            .expect_err("detail panel should time out");

    assert_eq!(error.kind(), "timeout");
    assert_eq!(*driver.clicked.lock().expect("clicked"), Some(1));
}

fn place(index: usize) -> PlaceRef {
    PlaceRef {
        index,
        title: format!("Place {index}"),
        detail_url: format!("https://www.google.com/maps/place/{index}"),
    }
}

#[derive(Clone)]
struct ScriptedDetailPanel {
    click_result: ScriptedOutcome,
    wait_for_detail_panel: ScriptedOutcome,
    clicked: Arc<Mutex<Option<usize>>>,
    waits: Arc<Mutex<usize>>,
    events: Arc<Mutex<Vec<String>>>,
}

impl Default for ScriptedDetailPanel {
    fn default() -> Self {
        Self {
            click_result: ScriptedOutcome::Ok,
            wait_for_detail_panel: ScriptedOutcome::Ok,
            clicked: Arc::new(Mutex::new(None)),
            waits: Arc::new(Mutex::new(0)),
            events: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

#[derive(Clone, Copy)]
enum ScriptedOutcome {
    Ok,
    Navigation(&'static str),
    Timeout(&'static str),
}

impl ScriptedOutcome {
    fn into_stage_result(self) -> Result<(), StageError> {
        match self {
            Self::Ok => Ok(()),
            Self::Navigation(message) => Err(StageError::Navigation(message.to_string())),
            Self::Timeout(message) => Err(StageError::Timeout(message.to_string())),
        }
    }
}

impl DetailPanelDriver for ScriptedDetailPanel {
    fn click_result(
        &self,
        place: &PlaceRef,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let place_index = place.index;
        let clicked = self.clicked.clone();
        let result = self.click_result.clone();
        let events = self.events.clone();

        async move {
            *clicked.lock().expect("clicked") = Some(place_index);
            events
                .lock()
                .expect("events")
                .push(format!("click:{place_index}"));
            result.into_stage_result()
        }
    }

    fn wait_for_detail_panel(
        &self,
        _timeout: Duration,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let waits = self.waits.clone();
        let result = self.wait_for_detail_panel.clone();
        let events = self.events.clone();

        async move {
            *waits.lock().expect("waits") += 1;
            events.lock().expect("events").push("wait".to_string());
            result.into_stage_result()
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
