use std::sync::Arc;

use aws_lambda_events::sqs;
use db::files::FilesRepo;
use lambda_runtime::{run, service_fn, tracing, Error, LambdaEvent};
use services::{
    bedrock::BedrockService, files::FileService, kms::Kms, s3_bucket::S3BucketService,
    sqs::SqSService,
};

mod config;
mod event_handler;
use event_handler::function_handler;

use crate::config::Config;

#[tokio::main]
async fn main() -> Result<(), Error> {
    tracing::init_default_subscriber();
    let config = Config::init();
    let database = db::Database::connect(config.database_url.as_str(), true, 2)
        .await
        .expect("failed to connect to db");

    let s3_service = S3BucketService::new(config.bucket_name).await;
    let kms_service = Kms::new(config.kms_key_id).await;
    let sqs_file_queue = SqSService::new(config.sqs_file_url).await;
    let file_service = FileService::new(
        Arc::new(FilesRepo::new(database.pool.clone())),
        Arc::new(s3_service),
        Arc::new(kms_service),
        Arc::new(sqs_file_queue),
    );

    let file_service = &file_service;
    let bedrock_service = BedrockService::new().await;
    let bedrock = &bedrock_service;
    let database = &database;
    run(service_fn(
        move |event: LambdaEvent<sqs::SqsEvent>| async move {
            database.refresh_token().await?;
            function_handler(event, file_service, bedrock).await
        },
    ))
    .await
}
