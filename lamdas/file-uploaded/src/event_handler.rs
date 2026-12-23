use std::collections::HashMap;

use aws_lambda_events::sqs;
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

/// This is the main body for the function.
/// Write your code inside it.
/// There are some code example in the following URLs:
/// - https://github.com/awslabs/aws-lambda-rust-runtime/tree/main/examples
/// - https://github.com/aws-samples/serverless-rust-demo/
pub(crate) async fn function_handler(
    event: LambdaEvent<sqs::SqsEvent>,
    file_service: &FileService,
    bedrock_service: &BedrockService,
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
            .map_err(|_| format!("Error fetching the user id for file id {}", file_id))?;

        let user_id = user_id
            .ok_or_else(|| format!("user id not found for file id: {}", file_id))
            .inspect_err(|e| tracing::error!("{e}"))?;

        match file_service
            .update_file_embedding_status(&file_id, &user_id, FileEmbeddingStatus::Indexing)
            .await
        {
            Ok(_) => {}
            Err(e) => {
                let error = format!("could not update file status file id: {file_id}: {e}");
                tracing::error!("{error}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, error.clone())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(error.into());
            }
        };
        let file_bytes = match file_service.get_bytes_for_file(&user_id, &file_id).await {
            Ok(bytes) => bytes,
            Err(e) => {
                let error = format!("could not download file bytes for file id: {file_id}: {e}");
                tracing::error!("{error}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, error.clone())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(error.into());
            }
        };

        let file_meta_data = match file_service.get_file_meta_data(&file_id, &user_id).await {
            Ok(Some(metadata)) => metadata,
            Ok(None) => {
                let error = format!("could not find file metadata for file id: {file_id}");
                tracing::error!("{error}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, error.clone())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(error.into());
            }
            Err(e) => {
                let error = format!("could not get file metadata for file id: {file_id}: {e}");
                tracing::error!("{error}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, error.clone())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(error.into());
            }
        };

        let ext = match File::get_file_format(file_meta_data.ext) {
            Some(e) => e,
            None => {
                let error = format!("could not find extension for file id: {file_id}");
                tracing::error!("{error}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, error.clone())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(error.into());
            }
        };
        // pdf-extract panics on some PDFs, spawn_blocking turns the panic into an error
        let bytes = file_bytes.bytes;
        let extracted = tokio::task::spawn_blocking(move || File::extract_text(ext, &bytes))
            .await
            .unwrap_or_else(|e| Err(format!("text extraction crashed: {e}").into()));

        let text = match extracted {
            Ok(str) => str,
            Err(e) => {
                let error = format!("could not extract text for file id: {file_id}, {e}");
                tracing::error!("{error}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, error.clone())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(error.into());
            }
        };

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

        let embeddings = match embeddings.into_iter().collect::<Result<Vec<_>, _>>() {
            Ok(e) => e,
            Err(error) => {
                tracing::error!("{error} for file id: {file_id}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, error.clone())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(error.into());
            }
        };
        let file_key = match file_service
            .kms_service
            .decrypt_data_key(&file_id.to_string(), &file_meta_data.enc_key)
            .await
        {
            Ok(e) => e,
            Err(error) => {
                tracing::error!("{error}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, error.to_string())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(error.into());
            }
        };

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

        let encrypted_chunks = match encrypted_chunks {
            Ok(c) => c,
            Err(error) => {
                tracing::error!("{error}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, error.clone())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(error.into());
            }
        };
        // now update the file embeddings
        let mut embeddings_by_idx: HashMap<_, _> = embeddings.into_iter().collect();

        let chunk_info = encrypted_chunks
            .into_iter()
            .map(|(idx, sealed)| {
                let embedding = embeddings_by_idx.remove(&idx).ok_or_else(|| {
                    format!("missing embedding for file id: {file_id}, index: {idx}")
                })?;
                Ok(FileChunk {
                    file_id,
                    index: idx,
                    nonce: sealed.nonce,
                    encrypted_content: sealed.encrypted_bytes,
                    embedding,
                })
            })
            .collect::<Result<Vec<_>, String>>();

        let chunks = match chunk_info {
            Ok(c) => c,
            Err(err) => {
                tracing::error!("{err} for file id: {file_id}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, err.clone())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(err.into());
            }
        };

        match file_service
            .update_file_embeddings(chunks, &file_id, &user_id)
            .await
        {
            Ok(_) => {}
            Err(err) => {
                tracing::error!("{err} for file id: {file_id}");
                if let Err(db_err) = file_service
                    .update_file_embedding_error(&file_id, &user_id, err.to_string())
                    .await
                {
                    tracing::error!(%file_id, error = %db_err, "failed to save error on file row");
                }
                return Err(err.into());
            }
        };
    }
    Ok(())
}
