//! Event definitions and traits

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::fmt::Debug;
use time::OffsetDateTime;
use uuid::Uuid;

/// Event trait
///
/// All events must implement this trait to be published through the event bus.
pub trait Event: Send + Sync + Debug + 'static {
    /// Get event name
    fn event_name(&self) -> &str;

    /// Get event ID
    fn event_id(&self) -> Uuid;

    /// Get event timestamp
    fn timestamp(&self) -> OffsetDateTime;

    /// Cast to Any for downcasting
    fn as_any(&self) -> &dyn Any;

    /// Clone the event (box clone pattern)
    fn clone_event(&self) -> Box<dyn Event>;
}

/// Base event metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventMetadata {
    /// Unique event ID
    pub id: Uuid,

    /// Event name/type
    pub name: String,

    /// Timestamp when event was created (UTC; serialized as RFC 3339)
    #[serde(with = "crate::rfc3339")]
    pub timestamp: OffsetDateTime,

    /// Optional correlation ID for tracing
    pub correlation_id: Option<Uuid>,

    /// Optional causation ID (ID of the event that caused this event)
    pub causation_id: Option<Uuid>,

    /// Custom metadata
    pub metadata: serde_json::Value,
}

impl EventMetadata {
    /// Create new event metadata
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            timestamp: OffsetDateTime::now_utc(),
            correlation_id: None,
            causation_id: None,
            metadata: serde_json::Value::Object(serde_json::Map::new()),
        }
    }

    /// Set correlation ID
    pub fn with_correlation_id(mut self, id: Uuid) -> Self {
        self.correlation_id = Some(id);
        self
    }

    /// Set causation ID
    pub fn with_causation_id(mut self, id: Uuid) -> Self {
        self.causation_id = Some(id);
        self
    }
}

/// Domain event (for event sourcing)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainEvent {
    /// Event metadata
    #[serde(flatten)]
    pub metadata: EventMetadata,

    /// Aggregate ID
    pub aggregate_id: String,

    /// Aggregate type
    pub aggregate_type: String,

    /// Event version (for schema evolution)
    pub version: u32,

    /// Event payload
    pub payload: serde_json::Value,
}

impl DomainEvent {
    /// Create new domain event
    pub fn new(
        event_name: impl Into<String>,
        aggregate_id: impl Into<String>,
        aggregate_type: impl Into<String>,
        payload: serde_json::Value,
    ) -> Self {
        Self {
            metadata: EventMetadata::new(event_name),
            aggregate_id: aggregate_id.into(),
            aggregate_type: aggregate_type.into(),
            version: 1,
            payload,
        }
    }
}

/// Event handler trait
#[async_trait]
pub trait EventHandler<E: Event>: Send + Sync {
    /// Handle the event
    async fn handle(&self, event: &E) -> Result<(), EventHandlerError>;
}

/// Event handler error
#[derive(Debug, thiserror::Error)]
pub enum EventHandlerError {
    #[error("Handler failed: {0}")]
    HandlerFailed(String),

    #[error("Event processing error: {0}")]
    ProcessingError(String),

    #[error("Handler not found for event: {0}")]
    HandlerNotFound(String),
}

/// Type-erased event handler
#[async_trait]
pub trait DynEventHandler: Send + Sync {
    /// Handle event (type-erased)
    async fn handle_dyn(&self, event: &dyn Event) -> Result<(), EventHandlerError>;

    /// Clone the handler
    fn clone_handler(&self) -> Box<dyn DynEventHandler>;
}

/// Wrapper for typed event handlers
pub struct TypedEventHandler<E: Event, H: EventHandler<E>> {
    handler: H,
    _phantom: std::marker::PhantomData<E>,
}

impl<E: Event, H: EventHandler<E>> TypedEventHandler<E, H> {
    pub fn new(handler: H) -> Self {
        Self {
            handler,
            _phantom: std::marker::PhantomData,
        }
    }
}

impl<E: Event, H: EventHandler<E> + Clone> Clone for TypedEventHandler<E, H> {
    fn clone(&self) -> Self {
        Self {
            handler: self.handler.clone(),
            _phantom: std::marker::PhantomData,
        }
    }
}

/// A `TypedEventHandler` is itself a handler for `E`, so wrapping is idempotent.
/// This keeps `EventBus::subscribe` — which now requires `H: EventHandler<E>` so
/// the event type cannot be stated wrongly — usable with both a bare handler and
/// an already-wrapped one.
#[async_trait]
impl<E: Event, H: EventHandler<E>> EventHandler<E> for TypedEventHandler<E, H> {
    async fn handle(&self, event: &E) -> Result<(), EventHandlerError> {
        self.handler.handle(event).await
    }
}

#[async_trait]
impl<E: Event + Clone, H: EventHandler<E> + Clone + 'static> DynEventHandler
    for TypedEventHandler<E, H>
{
    async fn handle_dyn(&self, event: &dyn Event) -> Result<(), EventHandlerError> {
        if let Some(typed_event) = event.as_any().downcast_ref::<E>() {
            self.handler.handle(typed_event).await
        } else {
            Err(EventHandlerError::HandlerFailed(
                "Type mismatch".to_string(),
            ))
        }
    }

    fn clone_handler(&self) -> Box<dyn DynEventHandler> {
        Box::new(Self {
            handler: self.handler.clone(),
            _phantom: std::marker::PhantomData,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    #[allow(dead_code)]
    struct TestEvent {
        metadata: EventMetadata,
        data: String,
    }

    impl TestEvent {
        #[allow(dead_code)]
        fn new(data: String) -> Self {
            Self {
                metadata: EventMetadata::new("test_event"),
                data,
            }
        }
    }

    impl Event for TestEvent {
        fn event_name(&self) -> &str {
            &self.metadata.name
        }

        fn event_id(&self) -> Uuid {
            self.metadata.id
        }

        fn timestamp(&self) -> OffsetDateTime {
            self.metadata.timestamp
        }

        fn as_any(&self) -> &dyn Any {
            self
        }

        fn clone_event(&self) -> Box<dyn Event> {
            Box::new(self.clone())
        }
    }

    #[test]
    fn test_event_metadata() {
        let metadata = EventMetadata::new("test_event").with_correlation_id(Uuid::new_v4());

        assert_eq!(metadata.name, "test_event");
        assert!(metadata.correlation_id.is_some());
    }

    #[test]
    fn test_domain_event() {
        let event = DomainEvent::new(
            "user_created",
            "user-123",
            "User",
            serde_json::json!({"name": "Alice"}),
        );

        assert_eq!(event.metadata.name, "user_created");
        assert_eq!(event.aggregate_id, "user-123");
        assert_eq!(event.aggregate_type, "User");
    }

    fn fixed_metadata() -> EventMetadata {
        EventMetadata {
            id: Uuid::parse_str("6f2c1e8a-3b4d-4c5e-9f60-718293a4b5c6").unwrap(),
            name: "user_created".to_string(),
            timestamp: OffsetDateTime::from_unix_timestamp(1_767_323_045)
                .unwrap()
                .replace_millisecond(123)
                .unwrap(),
            correlation_id: None,
            causation_id: None,
            metadata: serde_json::json!({}),
        }
    }

    #[test]
    fn event_metadata_json_is_pinned() {
        let json = serde_json::to_string(&fixed_metadata()).unwrap();
        assert_eq!(
            json,
            r#"{"id":"6f2c1e8a-3b4d-4c5e-9f60-718293a4b5c6","name":"user_created","timestamp":"2026-01-02T03:04:05.123Z","correlation_id":null,"causation_id":null,"metadata":{}}"#
        );
    }

    #[test]
    fn event_metadata_timestamp_keeps_chronos_fraction_padding() {
        // chrono pads the fraction to 3/6/9 digits; `time`'s own RFC 3339
        // would write `.12` / `.1234` here and change the stored bytes.
        let mut meta = fixed_metadata();
        meta.timestamp = meta.timestamp.replace_millisecond(120).unwrap();
        let json = serde_json::to_string(&meta).unwrap();
        assert!(
            json.contains(r#""timestamp":"2026-01-02T03:04:05.120Z""#),
            "{json}"
        );

        meta.timestamp = meta.timestamp.replace_microsecond(123_400).unwrap();
        let json = serde_json::to_string(&meta).unwrap();
        assert!(
            json.contains(r#""timestamp":"2026-01-02T03:04:05.123400Z""#),
            "{json}"
        );

        // A non-UTC offset is written in UTC, as `DateTime<Utc>` always was.
        meta.timestamp = fixed_metadata()
            .timestamp
            .to_offset(time::UtcOffset::from_hms(2, 0, 0).unwrap());
        let json = serde_json::to_string(&meta).unwrap();
        assert!(
            json.contains(r#""timestamp":"2026-01-02T03:04:05.123Z""#),
            "{json}"
        );
    }

    #[test]
    fn event_metadata_deserializes_chrono_json() {
        // Exactly what the chrono-based version serialized.
        let old = r#"{"id":"6f2c1e8a-3b4d-4c5e-9f60-718293a4b5c6","name":"user_created","timestamp":"2026-01-02T03:04:05.123Z","correlation_id":null,"causation_id":null,"metadata":{}}"#;
        let parsed: EventMetadata = serde_json::from_str(old).unwrap();
        assert_eq!(parsed.timestamp, fixed_metadata().timestamp);

        // chrono also accepted (and other producers emit) `+00:00` and
        // nanosecond precision.
        let nanos = r#"{"id":"6f2c1e8a-3b4d-4c5e-9f60-718293a4b5c6","name":"x","timestamp":"2026-01-02T03:04:05.123456789+00:00","correlation_id":null,"causation_id":null,"metadata":{}}"#;
        let parsed: EventMetadata = serde_json::from_str(nanos).unwrap();
        assert_eq!(parsed.timestamp.nanosecond(), 123_456_789);
    }

    #[test]
    fn domain_event_json_is_pinned_and_round_trips() {
        let event = DomainEvent {
            metadata: fixed_metadata(),
            aggregate_id: "user-123".to_string(),
            aggregate_type: "User".to_string(),
            version: 1,
            payload: serde_json::json!({"name": "Alice"}),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"id":"6f2c1e8a-3b4d-4c5e-9f60-718293a4b5c6","name":"user_created","timestamp":"2026-01-02T03:04:05.123Z","correlation_id":null,"causation_id":null,"metadata":{},"aggregate_id":"user-123","aggregate_type":"User","version":1,"payload":{"name":"Alice"}}"#
        );
        let back: DomainEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(back.metadata.timestamp, event.metadata.timestamp);
    }
}
