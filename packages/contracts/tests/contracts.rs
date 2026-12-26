//! Envelope round-trips, topic names and event payloads.

use chrono::Utc;
use ed_contracts::events::document::{DocumentCreatedEvent, DocumentUpdatedEvent};
use ed_contracts::{topics, EventMessage};
use serde_json::json;
use uuid::Uuid;

fn created(id: Uuid) -> DocumentCreatedEvent {
    DocumentCreatedEvent {
        document_id: id,
        title: "Sprint".into(),
        created_by: id,
        occurred_at: Utc::now(),
    }
}

#[test]
fn envelope_round_trip_keeps_identity_and_payload() {
    let id = Uuid::from_u128(1);
    let event = EventMessage::new(
        topics::document::CREATED,
        topics::document::CREATED,
        created(id),
        "doc-service",
    );

    let text = serde_json::to_string(&event).expect("serialise");
    let back: EventMessage<DocumentCreatedEvent> =
        serde_json::from_str(&text).expect("deserialise");

    assert_eq!(back.id, event.id);
    assert_eq!(back.service_name, "doc-service");
    assert_eq!(back.correlation_id, event.correlation_id);
    assert_eq!(back.data.expect("data").document_id, id);
}

#[test]
fn envelope_uses_camel_case_in_json() {
    let event: EventMessage<serde_json::Value> =
        EventMessage::new("t", "t", json!({"x": 1}), "test");
    let text = serde_json::to_string(&event).expect("serialise");
    for key in [
        "occurredAt",
        "serviceName",
        "correlationId",
        "schemaVersion",
    ] {
        assert!(text.contains(&format!("\"{key}\"")), "missing {key}");
    }
}

#[test]
fn envelope_with_correlation_keeps_caller_id() {
    let event: EventMessage<serde_json::Value> =
        EventMessage::new("t", "t", json!({}), "svc").with_correlation("my-trace-123");
    assert_eq!(event.correlation_id, "my-trace-123");
}

#[test]
fn envelope_omits_missing_data() {
    let mut event: EventMessage<serde_json::Value> = EventMessage::new("t", "t", json!({}), "svc");
    event.data = None;
    let text = serde_json::to_string(&event).expect("serialise");
    assert!(!text.contains("\"data\""));
}

#[test]
fn topic_names_are_stable() {
    assert_eq!(topics::document::CREATED, "document.created");
    assert_eq!(topics::document::UPDATED, "document.updated");
    assert_eq!(topics::document::DELETED, "document.deleted");
}

#[test]
fn update_event_round_trips() {
    let event = DocumentUpdatedEvent {
        document_id: Uuid::from_u128(2),
        title: "Plan".into(),
        new_version_seq: 3,
    };
    let value = serde_json::to_value(&event).expect("serialise");
    let back: DocumentUpdatedEvent = serde_json::from_value(value).expect("deserialise");
    assert_eq!(back.new_version_seq, 3);
}
