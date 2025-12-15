//! Tracing 功能的入口模块，绑定 OpenTelemetry 协议
//! 
//! 本模块提供 Rust tracing 与 OpenTelemetry 协议的集成，默认使用 OpenObserve 作为
//! 收集器和可视化平台，同时将数据记录到 stdout 用于本地调试。
//! 
//! ## OTLP (OpenTelemetry Protocol)
//! 
//! OTLP 是 OpenTelemetry Protocol 的缩写，是 OpenTelemetry 项目定义的用于传输
//! 遥测数据的标准协议。本模块使用 OTLP 通过 HTTP/1.1 协议将 traces 和 metrics
//! 数据导出到 OpenObserve。

use std::collections::HashMap;

use opentelemetry::trace::TracerProvider as _;
use opentelemetry::{global, KeyValue};
use opentelemetry_otlp::{WithExportConfig, WithHttpConfig};
use opentelemetry_sdk::trace::SdkTracerProvider;
use opentelemetry_sdk::{
    metrics::{MeterProviderBuilder, PeriodicReader, SdkMeterProvider},
    trace::{RandomIdGenerator, Sampler},
    Resource,
};
use opentelemetry_semantic_conventions::resource::{
    DEPLOYMENT_ENVIRONMENT_NAME, SERVICE_NAME, SERVICE_VERSION,
};
use tracing_core::Level;
use tracing_opentelemetry::{MetricsLayer, OpenTelemetryLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// OpenObserve 配置
/// 
/// 用于配置 OpenObserve 作为收集器和可视化平台，同时支持启用 stdout exporter 用于本地调试。
#[derive(Debug, Clone)]
pub struct OpenObserveConfig {
    /// OpenObserve 端点基础 URL（例如：http://localhost:5080）
    pub endpoint: String,
    /// 组织名称
    pub organization: String,
    /// 流名称
    pub stream_name: String,
    /// 授权 token（Basic auth）
    pub authorization: String,
    /// 服务名称（默认使用 CARGO_PKG_NAME）
    pub service_name: Option<String>,
    /// 服务版本（默认使用 CARGO_PKG_VERSION）
    pub service_version: Option<String>,
    /// 环境名称（默认：develop）
    pub environment: Option<String>,
    /// 是否启用 stdout exporter（用于调试，默认：true）
    /// 
    /// 启用后，metrics 数据会同时输出到 stdout，方便本地开发和调试。
    pub enable_stdout: bool,
    /// Metrics 导出间隔（秒，默认：30）
    pub metrics_export_interval_secs: u64,
}

impl Default for OpenObserveConfig {
    fn default() -> Self {
        Self {
            endpoint: "http://localhost:5080".to_string(),
            organization: "default".to_string(),
            stream_name: "default".to_string(),
            authorization: String::new(),
            service_name: None,
            service_version: None,
            environment: Some("develop".to_string()),
            enable_stdout: true,
            metrics_export_interval_secs: 30,
        }
    }
}

/// OpenTelemetry Guard，用于在程序结束时正确关闭 OpenTelemetry
pub struct OtelGuard {
    tracer_provider: SdkTracerProvider,
    meter_provider: SdkMeterProvider,
}

impl Drop for OtelGuard {
    fn drop(&mut self) {
        if let Err(err) = self.tracer_provider.shutdown() {
            eprintln!("Failed to shutdown tracer provider: {err:?}");
        }
        if let Err(err) = self.meter_provider.shutdown() {
            eprintln!("Failed to shutdown meter provider: {err:?}");
        }
    }
}

/// 创建 OpenTelemetry Resource
fn create_resource(config: &OpenObserveConfig) -> Resource {
    let service_name = config
        .service_name
        .clone()
        .unwrap_or_else(|| env!("CARGO_PKG_NAME").to_string());
    let service_version = config
        .service_version
        .clone()
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    let environment = config
        .environment
        .clone()
        .unwrap_or_else(|| "develop".to_string());

    Resource::builder()
        .with_attributes(vec![
            KeyValue::new(SERVICE_NAME, service_name),
            KeyValue::new(SERVICE_VERSION, service_version),
            KeyValue::new(DEPLOYMENT_ENVIRONMENT_NAME, environment),
        ])
        .build()
}

/// 创建 OpenObserve HTTP headers
/// 
/// 使用 OTLP 协议通过 HTTP/1.1 发送数据到 OpenObserve
fn create_http_headers(config: &OpenObserveConfig) -> HashMap<String, String> {
    let mut headers = HashMap::new();
    if !config.authorization.is_empty() {
        headers.insert("authorization".to_string(), config.authorization.clone());
    }
    headers.insert("organization".to_string(), config.organization.clone());
    headers.insert("stream-name".to_string(), config.stream_name.clone());
    headers
}

/// 初始化 MeterProvider
/// 
/// 配置 metrics 导出到 OpenObserve，如果启用 stdout，则同时输出到标准输出。
fn init_meter_provider(config: &OpenObserveConfig) -> SdkMeterProvider {
    // 使用 OTLP 协议通过 HTTP/1.1 导出 metrics 到 OpenObserve
    let exporter = opentelemetry_otlp::MetricExporter::builder()
        .with_http()
        .with_endpoint(format!("{}/api/{}/v1/metrics", config.endpoint, config.organization))
        .with_headers(create_http_headers(config))
        .build()
        .unwrap();

    let reader = PeriodicReader::builder(exporter)
        .with_interval(std::time::Duration::from_secs(config.metrics_export_interval_secs))
        .build();

    let mut builder = MeterProviderBuilder::default()
        .with_resource(create_resource(config))
        .with_reader(reader);

    // 如果启用 stdout，同时将 metrics 输出到标准输出用于调试
    if config.enable_stdout {
        let stdout_reader = PeriodicReader::builder(
            opentelemetry_stdout::MetricExporter::default(),
        )
        .build();
        builder = builder.with_reader(stdout_reader);
    }

    let meter_provider = builder.build();
    global::set_meter_provider(meter_provider.clone());
    meter_provider
}

/// 初始化 TracerProvider
/// 
/// 配置 traces 导出到 OpenObserve，使用 OTLP 协议通过 HTTP/1.1 发送。
fn init_tracer_provider(config: &OpenObserveConfig) -> SdkTracerProvider {
    // 使用 OTLP 协议通过 HTTP/1.1 导出 traces 到 OpenObserve
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .with_endpoint(format!("{}/api/{}/v1/traces", config.endpoint, config.organization))
        .with_headers(create_http_headers(config))
        .build()
        .unwrap();

    let provider = opentelemetry_sdk::trace::SdkTracerProvider::builder()
        .with_sampler(Sampler::ParentBased(Box::new(Sampler::TraceIdRatioBased(1.0))))
        .with_id_generator(RandomIdGenerator::default())
        .with_resource(create_resource(config))
        .with_batch_exporter(exporter)
        .build();

    global::set_tracer_provider(provider.clone());
    provider
}

/// 初始化 OpenTelemetry tracing subscriber
/// 
/// 这是 tracing 功能的入口函数，将 Rust tracing 与 OpenTelemetry 协议绑定。
/// 默认使用 OpenObserve 作为收集器和可视化平台，同时将 metrics 记录到 stdout。
/// 
/// # 参数
/// - `config`: OpenObserve 配置
/// - `log_level`: 日志级别（默认：INFO）
/// 
/// # 返回
/// 返回 `OtelGuard`，需要在程序生命周期内保持，用于正确关闭 OpenTelemetry
/// 
/// # 示例
/// ```rust,no_run
/// use sample_tracing_rust::tracing_opentelemetry::{init_tracing, OpenObserveConfig};
/// 
/// let config = OpenObserveConfig {
///     endpoint: "http://localhost:5080".to_string(),
///     authorization: "Basic xxx".to_string(),
///     ..Default::default()
/// };
/// 
/// let _guard = init_tracing(&config, None);
/// ```
pub fn init_tracing(config: &OpenObserveConfig, log_level: Option<Level>) -> OtelGuard {
    let meter_provider = init_meter_provider(config);
    let tracer_provider = init_tracer_provider(config);

    let tracer = tracer_provider.tracer("tracing-otel-subscriber");

    let level = log_level.unwrap_or(Level::INFO);
    tracing_subscriber::registry()
        .with(tracing_subscriber::filter::LevelFilter::from_level(level))
        .with(tracing_subscriber::fmt::layer())
        .with(MetricsLayer::new(meter_provider.clone()))
        .with(OpenTelemetryLayer::new(tracer))
        .init();

    OtelGuard {
        tracer_provider,
        meter_provider,
    }
}

