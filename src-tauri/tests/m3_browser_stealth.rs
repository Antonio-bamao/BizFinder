use bizfinder_core::domain::StageError;
use bizfinder_core::pipeline::browser::{
    browser_launch_args, BrowserDriver, BrowserLaunchOptions, BrowserStealthOptions,
    ChromiumoxidePageLoader,
};
use std::path::PathBuf;

#[test]
fn default_browser_launch_args_do_not_change_existing_behavior() {
    let options = launch_options(None);

    assert!(browser_launch_args(&options)
        .expect("launch args")
        .is_empty());
}

#[test]
fn browser_launch_args_include_user_agent_automation_flag_and_proxy_when_configured() {
    let options = launch_options(Some(BrowserStealthOptions {
        user_agent: Some("Mozilla/5.0 BizFinder Test".to_string()),
        disable_automation_controlled: true,
        proxy_server: Some("http://127.0.0.1:8080".to_string()),
    }));

    let args = browser_launch_args(&options).expect("launch args");

    assert!(args.contains(&"--user-agent=Mozilla/5.0 BizFinder Test".to_string()));
    assert!(args.contains(&"--disable-blink-features=AutomationControlled".to_string()));
    assert!(args.contains(&"--proxy-server=http://127.0.0.1:8080".to_string()));
}

#[test]
fn browser_launch_args_reject_empty_proxy_configuration() {
    let options = launch_options(Some(BrowserStealthOptions {
        user_agent: None,
        disable_automation_controlled: false,
        proxy_server: Some(" ".to_string()),
    }));

    let error = browser_launch_args(&options).expect_err("blank proxy should fail");

    assert!(matches!(error, StageError::Navigation(_)));
    assert!(error.to_string().contains("proxy"));
}

#[test]
fn chromiumoxide_driver_implements_browser_driver_boundary() {
    fn driver_name(driver: &impl BrowserDriver) -> &'static str {
        driver.driver_name()
    }

    assert_eq!(driver_name(&ChromiumoxidePageLoader), "chromiumoxide");
}

fn launch_options(stealth: Option<BrowserStealthOptions>) -> BrowserLaunchOptions {
    BrowserLaunchOptions {
        chrome_executable: PathBuf::from(r"C:\Chrome\chrome.exe"),
        profile_dir: PathBuf::from(r"C:\BizFinder\profile"),
        visible: false,
        navigation_timeout_secs: 15,
        diagnostics: None,
        stealth,
    }
}
