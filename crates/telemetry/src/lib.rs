use serde::{Deserialize, Serialize};

/// Telemetry lokal saja, opt-in, dilarang mengirim isi kode pengguna.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalMetric {
    pub name: String,
    pub value_ms: f64,
}

#[derive(Debug, Default)]
pub struct TelemetryStore {
    pub enabled: bool,
    metrics: Vec<LocalMetric>,
}

impl TelemetryStore {
    pub fn new(opt_in: bool) -> Self {
        Self {
            enabled: opt_in,
            metrics: Vec::new(),
        }
    }

    pub fn record_timing(&mut self, name: impl Into<String>, value_ms: f64) {
        if !self.enabled {
            return;
        }
        self.metrics.push(LocalMetric {
            name: name.into(),
            value_ms,
        });
    }

    pub fn snapshot(&self) -> &[LocalMetric] {
        &self.metrics
    }
}
