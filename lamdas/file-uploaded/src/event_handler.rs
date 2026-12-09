use aws_lambda_events::event::s3::S3Event;
use lambda_runtime::{tracing, Error, LambdaEvent};
use services::files::FileService;

/// This is the main body for the function.
/// Write your code inside it.
/// There are some code example in the following URLs:
/// - https://github.com/awslabs/aws-lambda-rust-runtime/tree/main/examples
/// - https://github.com/aws-samples/serverless-rust-demo/
pub(crate) async fn function_handler(
    event: LambdaEvent<S3Event>,
    file_service: &FileService,
) -> Result<(), Error> {
    // Extract some useful information from the request
    let payload = event.payload;
    for record in payload.records {
        let Some(key) = record.s3.object.key else {
            tracing::warn!("S3 record without an object key");
            continue;
        };
        tracing::info!(%key, "file uploaded");
    }

    Ok(())
}
