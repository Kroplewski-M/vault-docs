use aws_lambda_events::sqs;
use domain::files::{File, FileFormat};
use lambda_runtime::{tracing, Error, LambdaEvent};
use services::files::FileService;
use text_splitter::{ChunkConfig, MarkdownSplitter, TextSplitter};
use uuid::Uuid;

/// This is the main body for the function.
/// Write your code inside it.
/// There are some code example in the following URLs:
/// - https://github.com/awslabs/aws-lambda-rust-runtime/tree/main/examples
/// - https://github.com/aws-samples/serverless-rust-demo/
pub(crate) async fn function_handler(
    event: LambdaEvent<sqs::SqsEvent>,
    file_service: &FileService,
) -> Result<(), Error> {
    // Extract some useful information from the request
    let payload = event.payload;
    for record in payload.records {
        let Some(key) = record.body else {
            tracing::warn!("S3 record without an object key");
            continue;
        };
        tracing::info!(%key, "file uploaded");

        let Ok(file_id) = Uuid::try_parse(&key) else {
            tracing::error!("file name was not Uuid");
            continue;
        };

        let user_id = file_service
            .get_user_id_for_file_id(&file_id)
            .await
            .map_err(|_| format!("Error feting the user id for file id {}", file_id))?;

        let user_id =
            user_id.ok_or_else(|| format!("user id not found for file id: {}", file_id))?;

        let file_bytes = file_service.get_bytes_for_file(&user_id, &file_id).await?;
        let file_meta_data = file_service
            .get_file_meta_data(&file_id, &user_id)
            .await?
            .ok_or_else(|| format!("file meta data not found for file id: {}", file_id))?;
        let ext = File::get_file_format(file_meta_data.ext)
            .ok_or_else(|| format!("file ext not found for file id: {}", file_id))?;
        let text = File::extract_text(ext, &file_bytes.bytes)
            .map_err(|_| format!("could not get text for file id: {}", file_id))?;

        let cfg = ChunkConfig::new(800..1500).with_overlap(150)?; // characters
        let text_chunks: Vec<&str> = match ext {
            FileFormat::Md => MarkdownSplitter::new(cfg).chunks(&text).collect(),
            _ => TextSplitter::new(cfg).chunks(&text).collect(),
        };
    }

    Ok(())
}
