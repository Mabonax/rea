#[derive(Clone, Copy)]
pub enum Event {
    Startup,
    Shutdown,
    Allowed,
    Rejected,
    Updated,
    StateError,
    HealthDegraded,
    PermissionGranted,
    PermissionRevoked,
}

pub fn record(event: Event) {
    let id = match event {
        Event::Startup => "service.started",
        Event::Shutdown => "service.stopped",
        Event::Allowed => "authorization.allowed",
        Event::Rejected => "authorization.rejected",
        Event::Updated => "config.updated",
        Event::StateError => "config.failed",
        Event::HealthDegraded => "health.degraded",
        Event::PermissionGranted => "permission.granted",
        Event::PermissionRevoked => "permission.revoked",
    };
    record_component("rea-core", id, &[]);
}

/// Emit a bounded structured event. Identifiers are chosen by the component.
pub fn record_component(component: &str, event: &str, fields: &[(&str, &str)]) {
    if component.len() > 32 || event.len() > 64 {
        return;
    }
    let mut payload = serde_json::Map::new();
    for &(key, value) in fields.iter().take(4) {
        if key.len() <= 32 && value.len() <= 96 {
            payload.insert(key.to_owned(), serde_json::Value::String(value.to_owned()));
        }
    }
    payload.insert("event_id".into(), event.into());
    payload.insert("event_schema".into(), 1.into());
    payload.insert("component".into(), component.into());
    eprintln!("{}", serde_json::Value::Object(payload));
}
