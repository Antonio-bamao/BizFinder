use std::time::Duration;

use bizfinder_core::pipeline::rate_limit::InteractionRateLimit;

#[test]
fn default_interaction_rate_limit_samples_between_two_and_six_seconds() {
    let rate_limit = InteractionRateLimit::two_to_six_seconds();

    for _ in 0..32 {
        let delay = rate_limit.sample_delay();
        assert!(delay >= Duration::from_secs(2));
        assert!(delay <= Duration::from_secs(6));
    }
}
