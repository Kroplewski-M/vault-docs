use aws_sdk_bedrockruntime::Client;
use aws_sdk_s3::primitives::Blob;
use serde::{Deserialize, Serialize};

use crate::{Result, error::internal, load_aws_config};

pub struct BedrockService {
    client: Client,
}
#[derive(Serialize)]
struct TitanReq<'a> {
    #[serde(rename = "inputText")]
    input_text: &'a str,
    dimensions: u32,
    normalize: bool,
}
#[derive(Deserialize)]
struct TitanResp {
    embedding: Vec<f32>,
}
const TITAN_V2: &str = "amazon.titan-embed-text-v2:0";
const EMBED_DIMS: usize = 1024;

impl BedrockService {
    pub async fn new() -> Self {
        let config = load_aws_config().await;
        let client = Client::new(&config);
        Self { client }
    }

    pub async fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let body = serde_json::to_vec(&TitanReq {
            input_text: text,
            dimensions: EMBED_DIMS as u32,
            normalize: true,
        })
        .map_err(internal)?;

        let resp = self
            .client
            .invoke_model()
            .model_id(TITAN_V2)
            .content_type("application/json")
            .accept("application/json")
            .body(Blob::new(body))
            .send()
            .await
            .map_err(internal)?;

        let parsed: TitanResp = serde_json::from_slice(resp.body().as_ref()).map_err(internal)?;
        if parsed.embedding.len() != EMBED_DIMS {
            return Err(internal(format!(
                "expected {EMBED_DIMS} dims, got {}",
                parsed.embedding.len()
            )));
        }
        Ok(parsed.embedding)
    }
}
