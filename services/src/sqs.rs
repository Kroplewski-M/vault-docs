use async_trait::async_trait;
use aws_sdk_sqs::Client;
use uuid::Uuid;

use crate::load_aws_config;

#[derive(Clone)]
pub struct SqSService {
    client: Client,
    queue_url: String,
}

#[async_trait]
pub trait SqSServiceTrait: Send + Sync {
    async fn send_file_uploaded(&self, file_id: Uuid) -> Result<(), aws_sdk_sqs::Error>;
}

impl SqSService {
    pub async fn new(queue_url: String) -> Self {
        let config = load_aws_config().await;
        let client = Client::new(&config);
        Self { client, queue_url }
    }
}

#[async_trait]
impl SqSServiceTrait for SqSService {
    async fn send_file_uploaded(&self, file_id: Uuid) -> Result<(), aws_sdk_sqs::Error> {
        let id = file_id.to_string();
        self.client
            .send_message()
            .queue_url(&self.queue_url)
            .message_body(&id)
            .message_group_id(&id)
            .message_deduplication_id(&id)
            .send()
            .await?;
        Ok(())
    }
}
