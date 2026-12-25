//! Event-bus trait and its lapin implementation.
//!
//! The trait has to be dyn-compatible (it lives behind `Arc<dyn IEventBus>`),
//! so `publish_value` takes pre-serialised JSON instead of a generic type.
//!
//! The connection is re-established on demand: if the broker restarts, the
//! next publish opens a new connection instead of failing for the rest of the
//! process lifetime.

use async_trait::async_trait;
use lapin::{
    options::{BasicPublishOptions, ConfirmSelectOptions, ExchangeDeclareOptions},
    publisher_confirm::Confirmation,
    types::FieldTable,
    BasicProperties, Channel, Connection, ConnectionProperties, ExchangeKind,
};
use tokio::sync::Mutex;

use crate::error::BrokerError;
use crate::topology::{Topology, TopologyDeclaration};

const EXCHANGE: &str = "ed.events";

#[async_trait]
pub trait IEventBus: Send + Sync {
    /// Publish a serialised event envelope to the `ed.events` exchange.
    async fn publish_value(
        &self,
        topic: &str,
        payload: serde_json::Value,
    ) -> Result<(), BrokerError>;

    /// Whether the broker connection is currently usable.
    async fn is_healthy(&self) -> bool;
}

struct Link {
    // Kept so the connection lives as long as the channel does.
    _connection: Connection,
    channel: Channel,
}

pub struct RabbitEventBus {
    url: String,
    topology: Topology,
    link: Mutex<Option<Link>>,
}

impl RabbitEventBus {
    pub async fn connect(url: &str, topology: Topology) -> Result<Self, BrokerError> {
        let link = open(url, &topology).await?;
        Ok(Self {
            url: url.to_string(),
            topology,
            link: Mutex::new(Some(link)),
        })
    }

    /// Return a live channel, reconnecting if the previous one was closed.
    async fn channel(&self) -> Result<Channel, BrokerError> {
        let mut link = self.link.lock().await;
        if let Some(current) = link.as_ref() {
            if current.channel.status().connected() {
                return Ok(current.channel.clone());
            }
            tracing::warn!("broker channel closed, reconnecting");
        }
        *link = None;
        let fresh = open(&self.url, &self.topology).await?;
        let channel = fresh.channel.clone();
        *link = Some(fresh);
        Ok(channel)
    }
}

async fn open(url: &str, topology: &Topology) -> Result<Link, BrokerError> {
    let connection = Connection::connect(url, ConnectionProperties::default()).await?;
    let channel = connection.create_channel().await?;
    channel
        .exchange_declare(
            EXCHANGE,
            ExchangeKind::Topic,
            ExchangeDeclareOptions {
                durable: true,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await?;
    topology.declare(&channel).await?;
    channel
        .confirm_select(ConfirmSelectOptions::default())
        .await?;
    Ok(Link {
        _connection: connection,
        channel,
    })
}

#[async_trait]
impl IEventBus for RabbitEventBus {
    async fn publish_value(
        &self,
        topic: &str,
        payload: serde_json::Value,
    ) -> Result<(), BrokerError> {
        let text = |key: &str| {
            payload
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let properties = BasicProperties::default()
            .with_content_type("application/json".into())
            .with_correlation_id(text("correlation_id").into())
            .with_message_id(text("id").into());
        let bytes = serde_json::to_vec(&payload)?;
        // Not `mandatory`: an event nobody subscribes to is simply dropped by
        // the exchange, which is normal for publish/subscribe.
        let confirm = self
            .channel()
            .await?
            .basic_publish(
                EXCHANGE,
                topic,
                BasicPublishOptions::default(),
                &bytes,
                properties,
            )
            .await?
            .await?;
        match confirm {
            Confirmation::Ack(_) => Ok(()),
            Confirmation::Nack(_) | Confirmation::NotRequested => Err(BrokerError::NotConnected),
        }
    }

    async fn is_healthy(&self) -> bool {
        self.channel().await.is_ok()
    }
}
