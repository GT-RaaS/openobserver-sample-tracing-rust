mod tracing_opentelemetry;

use tracing_opentelemetry::{init_tracing, OpenObserveConfig};

#[tokio::main]
async fn main() {
    let config = OpenObserveConfig {
        endpoint: "http://localhost:5080".to_string(),
        organization: "default".to_string(),
        stream_name: "default".to_string(),
        authorization: "Basic cm9vdEBleGFtcGxlLmNvbTpyckFRT200MVdQREQxbThz".to_string(),
        ..Default::default()
    };

    let _guard = init_tracing(&config, None);

    tracing::info_span!("sample_info_span").in_scope(|| {
        tracing::info!("Hello world!");
    });

    foo().await;

    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
}

#[tracing::instrument(name = "sample_tracing_rust::foo")]
async fn foo() {
    tracing::info!(
        monotonic_counter.foo = 1_u64,
        key_1 = "bar",
        key_2 = 10,
        "handle foo",
    );

    tracing::info!(histogram.baz = 10, "histogram example",);
}
