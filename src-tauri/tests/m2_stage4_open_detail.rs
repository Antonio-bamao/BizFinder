use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bizfinder_core::domain::{PlaceRef, StageError};
use bizfinder_core::pipeline::detail::{
    open_detail_batch_with_rate_limit_and_driver, open_detail_with_rate_limit_and_driver,
    DetailPanelDriver, OpenDetailOptions,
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

#[tokio::test]
async fn open_detail_batch_skips_failed_item_and_continues_with_next_place() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let driver = ScriptedDetailPanel {
        wait_by_index: vec![(
            1,
            ScriptedOutcome::Timeout("detail panel did not appear before timeout"),
        )],
        events: events.clone(),
        ..ScriptedDetailPanel::default()
    };
    let options = OpenDetailOptions {
        detail_timeout: Duration::from_millis(250),
    };

    let report = open_detail_batch_with_rate_limit_and_driver(
        &driver,
        &[place(0), place(1), place(2)],
        options,
        &NoInteractionDelayer,
    )
    .await
    .expect("batch should continue after one item timeout");

    assert_eq!(
        report
            .opened
            .iter()
            .map(|place| place.index)
            .collect::<Vec<_>>(),
        vec![0, 2]
    );
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(report.skipped[0].place.index, 1);
    assert_eq!(report.skipped[0].error_kind, "timeout");
    assert_eq!(
        events.lock().expect("events").as_slice(),
        ["click:0", "wait", "click:1", "wait", "click:2", "wait"]
    );
}

#[tokio::test]
async fn open_detail_batch_stops_on_captcha_instead_of_skipping() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let driver = ScriptedDetailPanel {
        wait_by_index: vec![(1, ScriptedOutcome::Captcha)],
        events: events.clone(),
        ..ScriptedDetailPanel::default()
    };
    let options = OpenDetailOptions {
        detail_timeout: Duration::from_millis(250),
    };

    let error = open_detail_batch_with_rate_limit_and_driver(
        &driver,
        &[place(0), place(1), place(2)],
        options,
        &NoInteractionDelayer,
    )
    .await
    .expect_err("captcha should pause the whole job");

    assert_eq!(error.kind(), "captcha_detected");
    assert_eq!(
        events.lock().expect("events").as_slice(),
        ["click:0", "wait", "click:1", "wait"]
    );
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
    wait_by_index: Vec<(usize, ScriptedOutcome)>,
    clicked: Arc<Mutex<Option<usize>>>,
    active_place: Arc<Mutex<Option<usize>>>,
    waits: Arc<Mutex<usize>>,
    events: Arc<Mutex<Vec<String>>>,
}

impl Default for ScriptedDetailPanel {
    fn default() -> Self {
        Self {
            click_result: ScriptedOutcome::Ok,
            wait_for_detail_panel: ScriptedOutcome::Ok,
            wait_by_index: Vec::new(),
            clicked: Arc::new(Mutex::new(None)),
            active_place: Arc::new(Mutex::new(None)),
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
    Captcha,
}

impl ScriptedOutcome {
    fn into_stage_result(self) -> Result<(), StageError> {
        match self {
            Self::Ok => Ok(()),
            Self::Navigation(message) => Err(StageError::Navigation(message.to_string())),
            Self::Timeout(message) => Err(StageError::Timeout(message.to_string())),
            Self::Captcha => Err(StageError::CaptchaDetected),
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
        let active_place = self.active_place.clone();
        let result = self.click_result.clone();
        let events = self.events.clone();

        async move {
            *clicked.lock().expect("clicked") = Some(place_index);
            *active_place.lock().expect("active place") = Some(place_index);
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
        let default_result = self.wait_for_detail_panel.clone();
        let wait_by_index = self.wait_by_index.clone();
        let active_place = self.active_place.clone();
        let events = self.events.clone();

        async move {
            *waits.lock().expect("waits") += 1;
            events.lock().expect("events").push("wait".to_string());
            let place_index = *active_place.lock().expect("active place");
            let result = place_index
                .and_then(|place_index| {
                    wait_by_index
                        .iter()
                        .find(|(index, _)| *index == place_index)
                        .map(|(_, outcome)| *outcome)
                })
                .unwrap_or(default_result);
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
