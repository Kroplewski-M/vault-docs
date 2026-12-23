pub mod bedrock;
mod error;
pub mod files;
pub mod kms;
pub mod s3_bucket;
pub mod session;
pub mod sqs;
pub mod users;

use aws_config::{BehaviorVersion, SdkConfig};
pub use error::{Error, Result};

pub async fn load_aws_config() -> SdkConfig {
    aws_config::load_defaults(BehaviorVersion::latest()).await
}
