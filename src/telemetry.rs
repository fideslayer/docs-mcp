//! Vendor-neutral OpenTelemetry setup for this service.

use std::{
    ffi::{OsStr, OsString},
    time::Duration,
};

use opentelemetry::{global, trace::TracerProvider as _};
use opentelemetry_otlp::{Protocol, WithExportConfig};
use opentelemetry_sdk::{Resource, trace::SdkTracerProvider};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

/// Owns the process-wide provider and flushes pending spans on drop.
#[must_use = "retain TelemetryGuard for the process lifetime to keep telemetry active"]
pub struct TelemetryGuard {
    provider: Option<SdkTracerProvider>,
}

impl Drop for TelemetryGuard {
    fn drop(&mut self) {
        if let Some(Err(error)) = self.provider.take().map(|provider| provider.shutdown()) {
            eprintln!("OpenTelemetry shutdown failed: {error}");
        }
    }
}

/// Initializes structured logs and optional OTLP tracing.
///
/// OTLP is enabled only when a standard OTLP endpoint variable is configured.
/// The service does not depend on Grafana, a collector vendor, or a hosted
/// backend.
pub fn init(service_name: &'static str) -> Result<TelemetryGuard, Box<dyn std::error::Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let fmt_layer = tracing_subscriber::fmt::layer().with_target(false);

    if otlp_enabled() {
        let resource = Resource::builder().with_service_name(service_name).build();
        let exporter = opentelemetry_otlp::SpanExporter::builder()
            .with_http()
            .with_protocol(Protocol::HttpBinary)
            .with_timeout(Duration::from_secs(5))
            .build()?;
        let provider = SdkTracerProvider::builder()
            .with_resource(resource)
            .with_batch_exporter(exporter)
            .build();
        let tracer = provider.tracer(service_name);
        global::set_tracer_provider(provider.clone());
        tracing_subscriber::registry()
            .with(filter)
            .with(fmt_layer)
            .with(tracing_opentelemetry::layer().with_tracer(tracer))
            .try_init()?;
        Ok(TelemetryGuard {
            provider: Some(provider),
        })
    } else {
        tracing_subscriber::registry()
            .with(filter)
            .with(fmt_layer)
            .try_init()?;
        Ok(TelemetryGuard { provider: None })
    }
}

fn otlp_enabled() -> bool {
    otlp_enabled_with(|key| std::env::var_os(key))
}

fn otlp_enabled_with(lookup: impl Fn(&str) -> Option<OsString>) -> bool {
    [
        "OTEL_EXPORTER_OTLP_ENDPOINT",
        "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
    ]
    .iter()
    .any(|key| lookup(key).is_some_and(|value| endpoint_is_configured(&value)))
}

fn endpoint_is_configured(value: &OsStr) -> bool {
    value.to_string_lossy().chars().any(|character| {
        !character.is_whitespace()
            && !matches!(
                character,
                '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}'
            )
    })
}

#[cfg(test)]
mod tests {
    use super::otlp_enabled_with;

    #[test]
    fn enables_otlp_for_each_supported_endpoint_variable() {
        for enabled_key in [
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
        ] {
            assert!(otlp_enabled_with(|key| {
                (key == enabled_key).then(|| "http://collector:4318".into())
            }));
        }
    }

    #[test]
    fn disables_otlp_when_endpoint_variables_are_absent_or_blank() {
        assert!(!otlp_enabled_with(|_| None));
        assert!(!otlp_enabled_with(|_| Some("".into())));
        assert!(!otlp_enabled_with(|_| Some(" \t\n".into())));
    }

    #[test]
    fn disables_otlp_when_endpoint_variables_are_unicode_whitespace_only() {
        for endpoint in ["\u{00A0}", "\u{2003}", "\u{202F}", "\u{3000}"] {
            for configured_key in [
                "OTEL_EXPORTER_OTLP_ENDPOINT",
                "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
            ] {
                assert!(
                    !otlp_enabled_with(|key| { (key == configured_key).then(|| endpoint.into()) }),
                    "{configured_key} must treat {endpoint:?} as blank"
                );
            }
        }
    }

    #[test]
    fn disables_otlp_when_endpoint_variables_are_invisible_only() {
        assert!(!otlp_enabled_with(|_| Some(
            "\u{200B}\u{200C}\u{200D}\u{2060}\u{FEFF}".into()
        )));
    }

    #[test]
    fn disables_otlp_when_endpoint_variables_mix_whitespace_and_invisible_characters() {
        assert!(!otlp_enabled_with(|_| Some(
            " \t\n\u{200B}\u{200C}\u{200D}\u{2060}\u{FEFF}\r".into()
        )));
    }

    #[test]
    fn enables_otlp_when_traces_endpoint_follows_a_blank_general_endpoint() {
        assert!(otlp_enabled_with(|key| match key {
            "OTEL_EXPORTER_OTLP_ENDPOINT" => Some(" \t\n".into()),
            "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT" => Some("http://collector:4318/v1/traces".into()),
            _ => None,
        }));
    }
}
