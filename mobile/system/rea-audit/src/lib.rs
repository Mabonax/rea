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
    eprintln!(
        "{}",
        serde_json::json!({"event_id":id,"event_schema":1,"component":"rea-core"})
    );
}
