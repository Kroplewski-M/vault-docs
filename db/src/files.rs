use async_trait::async_trait;
use domain::files::{FileChunk, FileEmbeddingStatus, FileMetaData, UserFile};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct FilesRepo {
    pool: PgPool,
}

impl FilesRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
pub trait FilesRepoTrait: Send + Sync {
    async fn update_file_embeddings(
        &self,
        chunks: Vec<FileChunk>,
        file_id: &Uuid,
        user_id: &Uuid,
    ) -> Result<(), sqlx::Error>;
    async fn get_user_id_for_file_id(&self, file_id: &Uuid) -> Result<Option<Uuid>, sqlx::Error>;
    async fn insert_file_metadata(&self, file: &FileMetaData) -> Result<Uuid, sqlx::Error>;
    async fn get_file_metadata(
        &self,
        file_id: &Uuid,
        user_id: &Uuid,
    ) -> Result<Option<FileMetaData>, sqlx::Error>;
    async fn delete_file_metadata(&self, id: &Uuid) -> Result<(), sqlx::Error>;
    async fn get_files_metadata_for_user(
        &self,
        user_id: &Uuid,
    ) -> Result<Vec<UserFile>, sqlx::Error>;
    async fn get_file_for_user(
        &self,
        file_id: &Uuid,
        user_id: &Uuid,
    ) -> Result<FileMetaData, sqlx::Error>;
    async fn update_file_embedding_error(
        &self,
        file_id: &Uuid,
        user_id: &Uuid,
        error: String,
    ) -> Result<(), sqlx::Error>;
    async fn update_file_embedding_status(
        &self,
        file_id: &Uuid,
        user_id: &Uuid,
        status: FileEmbeddingStatus,
    ) -> Result<(), sqlx::Error>;
}
#[async_trait]
impl FilesRepoTrait for FilesRepo {
    async fn update_file_embedding_status(
        &self,
        file_id: &Uuid,
        user_id: &Uuid,
        status: FileEmbeddingStatus,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE files SET status = $1 WHERE id = $2 AND user_id = $3")
            .bind(status)
            .bind(file_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    async fn update_file_embeddings(
        &self,
        chunks: Vec<FileChunk>,
        file_id: &Uuid,
        user_id: &Uuid,
    ) -> Result<(), sqlx::Error> {
        if chunks.is_empty() {
            self.update_file_embedding_error(file_id, user_id, "No Extractable Text".to_string())
                .await?;
            return Ok(());
        }

        //will throw if the file is not the users
        self.get_file_for_user(file_id, user_id).await?;
        let mut tx = self.pool.begin().await?;

        sqlx::query("DELETE from file_chunks WHERE file_id = $1")
            .bind(file_id)
            .execute(&mut *tx)
            .await?;

        let (file_ids, nonces, content, embeddings, indexes): (
            Vec<Uuid>,
            Vec<Vec<u8>>,
            Vec<Vec<u8>>,
            Vec<Vec<f32>>,
            Vec<i32>,
        ) = chunks
            .into_iter()
            .map(|c| {
                (
                    c.file_id,
                    c.nonce,
                    c.encrypted_content,
                    c.embedding,
                    c.index as i32,
                )
            })
            .collect();
        let embeddings: Vec<pgvector::Vector> =
            embeddings.into_iter().map(pgvector::Vector::from).collect();

        sqlx::query("INSERT INTO file_chunks (file_id, chunk_index, content_enc, nonce, embedding)
                       SELECT * FROM UNNEST($1::uuid[], $2::int4[], $3::bytea[], $4::bytea[], $5::vector[])")
            .bind(file_ids)
            .bind(indexes)
            .bind(content)
            .bind(nonces)
            .bind(embeddings)
            .execute(&mut *tx)
            .await?;

        let result = sqlx::query(
            "UPDATE files SET last_error = NULL, indexed_at = now(), status=$1 WHERE id = $2 AND user_id = $3",
        )
        .bind(FileEmbeddingStatus::Indexed)
        .bind(file_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        match result.rows_affected() {
            1 => {
                tx.commit().await?;
                Ok(())
            }
            0 => Err(sqlx::Error::RowNotFound), // tx is dropped here, which rolls back
            n => Err(sqlx::Error::Protocol(format!(
                "expected to update 1 row, updated {n}"
            ))),
        }
    }
    async fn update_file_embedding_error(
        &self,
        file_id: &Uuid,
        user_id: &Uuid,
        error: String,
    ) -> Result<(), sqlx::Error> {
        let mut tx = self.pool.begin().await?;

        let result = sqlx::query(
            "UPDATE files SET last_error = $1, status=$2 WHERE id = $3 AND user_id = $4",
        )
        .bind(error)
        .bind(FileEmbeddingStatus::Failed)
        .bind(file_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        match result.rows_affected() {
            1 => {
                tx.commit().await?;
                Ok(())
            }
            0 => Err(sqlx::Error::RowNotFound), // tx is dropped here, which rolls back
            n => Err(sqlx::Error::Protocol(format!(
                "expected to update 1 row, updated {n}"
            ))),
        }
    }
    async fn get_file_metadata(
        &self,
        file_id: &Uuid,
        user_id: &Uuid,
    ) -> Result<Option<FileMetaData>, sqlx::Error> {
        let file: Option<FileMetaData> = sqlx::query_as(
            "
                SELECT 
                id,
                original_name,
                ext,
                mime_type,
                size,
                user_id,
                encrypted_key AS enc_key,
                nonce,
                enc_version
                FROM files WHERE id = $1 AND user_id = $2",
        )
        .bind(file_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(file)
    }
    async fn get_user_id_for_file_id(&self, file_id: &Uuid) -> Result<Option<Uuid>, sqlx::Error> {
        let user_id: Option<Uuid> = sqlx::query_scalar("SELECT user_id FROM files WHERE id = $1")
            .bind(file_id)
            .fetch_optional(&self.pool)
            .await?;

        Ok(user_id)
    }
    async fn get_file_for_user(
        &self,
        file_id: &Uuid,
        user_id: &Uuid,
    ) -> Result<FileMetaData, sqlx::Error> {
        let file: FileMetaData = sqlx::query_as(
            "SELECT id, 
             original_name,
             ext,
             mime_type,
             size,
             user_id,
             encrypted_key AS enc_key,
             nonce,
             enc_version
             FROM files
             WHERE id = $1
             AND user_id = $2
            ",
        )
        .bind(file_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(file)
    }
    async fn get_files_metadata_for_user(
        &self,
        user_id: &Uuid,
    ) -> Result<Vec<UserFile>, sqlx::Error> {
        let files: Vec<UserFile> = sqlx::query_as(
            "SELECT id, original_name || '.' || ext AS full_name, size 
             from files 
             WHERE user_id = $1
             ORDER BY full_name",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(files)
    }

    async fn insert_file_metadata(&self, file: &FileMetaData) -> Result<Uuid, sqlx::Error> {
        let id = sqlx::query_scalar(
            "INSERT INTO files (id, original_name, ext, mime_type, size, user_id, encrypted_key, nonce, enc_version)
                    VALUES ($1,$2,$3,$4,$5,$6, $7, $8, $9)
            RETURNING id",
        )
        .bind(file.id)
        .bind(&file.original_name)
        .bind(&file.ext)
        .bind(&file.mime_type)
        .bind(file.size)
        .bind(file.user_id)
        .bind(&file.enc_key)
        .bind(&file.nonce)
        .bind(file.enc_version)
        .fetch_one(&self.pool)
        .await?;

        Ok(id)
    }
    async fn delete_file_metadata(&self, id: &Uuid) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM files WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use domain::models::EncVersion;

    use super::*;
    use crate::users::{UserRepo, UserRepoTrait};

    // files.user_id references users(id), so every test needs a user first
    async fn user(pool: &PgPool) -> Uuid {
        let id = Uuid::new_v4();
        UserRepo::new(pool.clone())
            .create_user_if_missing(id, &format!("{id}@test.local"))
            .await
            .unwrap();
        id
    }

    fn metadata(user_id: Uuid) -> FileMetaData {
        FileMetaData {
            id: Uuid::new_v4(),
            original_name: "notes.md".into(),
            ext: "md".into(),
            mime_type: "text/markdown".into(),
            size: 42,
            user_id,
            enc_key: Vec::<u8>::new(),
            nonce: Vec::<u8>::new(),
            enc_version: EncVersion::V1,
        }
    }

    async fn count(pool: &PgPool, id: Uuid) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM files WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn insert_returns_given_id_and_stores_fields(pool: PgPool) {
        let repo = FilesRepo::new(pool.clone());
        let file = metadata(user(&pool).await);

        let id = repo.insert_file_metadata(&file).await.unwrap();
        assert_eq!(id, file.id);

        let row: (String, String, String, i64, Uuid) = sqlx::query_as(
            "SELECT original_name, ext, mime_type, size, user_id FROM files WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            row,
            (
                file.original_name,
                file.ext,
                file.mime_type,
                file.size,
                file.user_id
            )
        );
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn insert_duplicate_id_is_rejected(pool: PgPool) {
        let repo = FilesRepo::new(pool.clone());
        let file = metadata(user(&pool).await);
        repo.insert_file_metadata(&file).await.unwrap();

        let err = repo.insert_file_metadata(&file).await.unwrap_err();
        assert!(
            err.as_database_error()
                .is_some_and(|e| e.is_unique_violation()),
            "expected unique violation, got {err:?}"
        );
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn insert_for_unknown_user_is_rejected(pool: PgPool) {
        let repo = FilesRepo::new(pool);
        let err = repo
            .insert_file_metadata(&metadata(Uuid::new_v4()))
            .await
            .unwrap_err();
        assert!(
            err.as_database_error()
                .is_some_and(|e| e.is_foreign_key_violation()),
            "expected foreign key violation, got {err:?}"
        );
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn insert_negative_size_is_rejected(pool: PgPool) {
        let repo = FilesRepo::new(pool.clone());
        let mut file = metadata(user(&pool).await);
        file.size = -1;

        let err = repo.insert_file_metadata(&file).await.unwrap_err();
        assert!(
            err.as_database_error()
                .is_some_and(|e| e.is_check_violation()),
            "expected check violation, got {err:?}"
        );
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn delete_removes_only_that_file(pool: PgPool) {
        let repo = FilesRepo::new(pool.clone());
        let user_id = user(&pool).await;
        let keep = metadata(user_id);
        let remove = metadata(user_id);
        repo.insert_file_metadata(&keep).await.unwrap();
        repo.insert_file_metadata(&remove).await.unwrap();

        repo.delete_file_metadata(&remove.id).await.unwrap();

        assert_eq!(count(&pool, remove.id).await, 0);
        assert_eq!(count(&pool, keep.id).await, 1);
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn delete_unknown_id_is_ok(pool: PgPool) {
        // the upload rollback path may call this for a row that's already gone
        let repo = FilesRepo::new(pool);
        repo.delete_file_metadata(&Uuid::new_v4()).await.unwrap();
    }
}
