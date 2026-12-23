use std::collections::HashMap;

use aws_lambda_events::sqs::{SqsBatchResponse, SqsEvent, SqsMessage};
use domain::files::{File, FileChunk, FileEmbeddingStatus, FileFormat};
use futures::{stream, StreamExt};
use lambda_runtime::{tracing, Error, LambdaEvent};
use services::{bedrock::BedrockService, files::FileService};
use text_splitter::{ChunkConfig, MarkdownSplitter, TextSplitter};
use uuid::Uuid;

struct FileChunks {
    file_id: Uuid,
    chunk_index: i32,
    text: String,
}

/// Processes each SQS message on its own and reports only the failed ones back.
/// The SQS trigger must have `ReportBatchItemFailures` enabled, otherwise failed
/// messages are deleted instead of retried.
pub(crate) async fn function_handler(
    event: LambdaEvent<SqsEvent>,
    file_service: &FileService,
    bedrock_service: &BedrockService,
) -> Result<SqsBatchResponse, Error> {
    let mut response = SqsBatchResponse::default();

    for record in event.payload.records {
        if let Err(e) = handle_record(&record, file_service, bedrock_service).await {
            tracing::error!(message_id = ?record.message_id, error = %e, "failed to process message");
            response.add_failure(record.message_id.unwrap_or_default());
        }
    }
    Ok(response)
}

/// Processes the file named in the message, saving any error on the file row.
async fn handle_record(
    record: &SqsMessage,
    file_service: &FileService,
    bedrock_service: &BedrockService,
) -> Result<(), Error> {
    let Some(file_id) = record.body.as_deref().and_then(|b| Uuid::try_parse(b).ok()) else {
        tracing::error!("message body is not a file id, skipping");
        return Ok(());
    };
    tracing::info!(%file_id, "file uploaded");

    let user_id = file_service
        .get_user_id_for_file_id(&file_id)
        .await?
        .ok_or_else(|| format!("user id not found for file id: {file_id}"))?;

    let result = process_file(file_id, user_id, file_service, bedrock_service).await;

    if let Err(e) = &result {
        if let Err(db_err) = file_service
            .update_file_embedding_error(&file_id, &user_id, e.to_string())
            .await
        {
            tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
        }
    }
    result
}

/// pdf-extract panics on some PDFs, spawn_blocking turns the panic into an error.
async fn extract_text(format: FileFormat, bytes: Vec<u8>) -> Result<String, Error> {
    tokio::task::spawn_blocking(move || File::extract_text(format, &bytes))
        .await
        .map_err(|e| format!("text extraction crashed: {e}"))?
}

async fn process_file(
    file_id: Uuid,
    user_id: Uuid,
    file_service: &FileService,
    bedrock_service: &BedrockService,
) -> Result<(), Error> {
    file_service
        .update_file_embedding_status(&file_id, &user_id, FileEmbeddingStatus::Indexing)
        .await?;

    let file_bytes = match file_service.get_bytes_for_file(&user_id, &file_id).await {
        Ok(bytes) => bytes,
        Err(e) => {
            let error = format!("could not download file bytes for file id: {file_id}: {e}");
            return Err(error.into());
        }
    };

    let file_meta_data = match file_service.get_file_meta_data(&file_id, &user_id).await {
        Ok(Some(metadata)) => metadata,
        Ok(None) => {
            let error = format!("could not find file metadata for file id: {file_id}");
            return Err(error.into());
        }
        Err(e) => {
            let error = format!("could not get file metadata for file id: {file_id}: {e}");
            return Err(error.into());
        }
    };

    let ext = match File::get_file_format(file_meta_data.ext) {
        Some(e) => e,
        None => {
            let error = format!("could not find extension for file id: {file_id}");
            return Err(error.into());
        }
    };
    let text = extract_text(ext, file_bytes.bytes)
        .await
        .map_err(|e| format!("could not extract text for file id: {file_id}, {e}"))?;

    let cfg = ChunkConfig::new(800..1500).with_overlap(150)?; // characters
    let text_chunks: Vec<&str> = match ext {
        FileFormat::Md => MarkdownSplitter::new(cfg).chunks(&text).collect(),
        FileFormat::Txt => TextSplitter::new(cfg).chunks(&text).collect(),
        FileFormat::Pdf => TextSplitter::new(cfg).chunks(&text).collect(),
    };

    let file_chunks: Vec<FileChunks> = text_chunks
        .iter()
        .enumerate()
        .map(|(i, chunk)| FileChunks {
            file_id,
            chunk_index: i as i32,
            text: chunk.to_string(),
        })
        .collect();

    let embeddings: Vec<Result<_, String>> = stream::iter(file_chunks.iter())
        .map(|c| async move {
            let embedding = bedrock_service.embed(&c.text).await.map_err(|e| {
                format!(
                    "could not get embedding for file id: {file_id}, index: {}: {e}",
                    c.chunk_index
                )
            })?;
            Ok((c.chunk_index, embedding))
        })
        .buffered(8)
        .collect()
        .await;

    let embeddings = embeddings.into_iter().collect::<Result<Vec<_>, _>>()?;
    let file_key = file_service
        .kms_service
        .decrypt_data_key(&file_id.to_string(), &file_meta_data.enc_key)
        .await?;

    // we have the embeddings, now we need to encrypt the text
    let encrypted_chunks = file_chunks
        .iter()
        .map(|c| {
            file_service
                .encrypt_chunk(&file_key, &c.file_id, c.chunk_index as u32, &c.text)
                .map(|sealed| (c.chunk_index, sealed))
                .map_err(|e| {
                    format!(
                        "could not encrypt chunk for file id: {file_id}, index: {}: {e}",
                        c.chunk_index
                    )
                })
        })
        .collect::<Result<Vec<_>, String>>();

    let encrypted_chunks = encrypted_chunks?;
    // now update the file embeddings
    let mut embeddings_by_idx: HashMap<_, _> = embeddings.into_iter().collect();

    let chunk_info = encrypted_chunks
        .into_iter()
        .map(|(idx, sealed)| {
            let embedding = embeddings_by_idx
                .remove(&idx)
                .ok_or_else(|| format!("missing embedding for file id: {file_id}, index: {idx}"))?;
            Ok(FileChunk {
                file_id,
                index: idx,
                nonce: sealed.nonce,
                encrypted_content: sealed.encrypted_bytes,
                embedding,
            })
        })
        .collect::<Result<Vec<_>, String>>();

    let chunks = chunk_info?;

    file_service
        .update_file_embeddings(chunks, &file_id, &user_id)
        .await?;

    Ok(())
}
