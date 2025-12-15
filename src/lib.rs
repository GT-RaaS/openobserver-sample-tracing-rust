//! Tracing 功能的入口模块，绑定 OpenTelemetry 协议
//! 
//! 提供 Rust tracing 与 OpenTelemetry 协议的集成，默认使用 OpenObserve 作为
//! 收集器和可视化平台，同时将数据记录到 stdout 用于本地调试。
//! 
//! ## OTLP (OpenTelemetry Protocol)
//! 
//! OTLP 是 OpenTelemetry Protocol 的缩写，是 OpenTelemetry 项目定义的用于传输
//! 遥测数据的标准协议。本模块使用 OTLP 通过 HTTP/1.1 协议将 traces 和 metrics
//! 数据导出到 OpenObserve。
//! 
//! # 示例
//! 
//! ```rust,no_run
//! use sample_tracing_rust::tracing_opentelemetry::{init_tracing, OpenObserveConfig};
//! 
//! let config = OpenObserveConfig {
//!     endpoint: "http://localhost:5080".to_string(),
//!     organization: "default".to_string(),
//!     stream_name: "default".to_string(),
//!     authorization: "Basic xxx".to_string(),
//!     ..Default::default()
//! };
//! 
//! let _guard = init_tracing(&config, None);
//! ```

pub mod tracing_opentelemetry;

pub use tracing_opentelemetry::{init_tracing, OpenObserveConfig, OtelGuard};

