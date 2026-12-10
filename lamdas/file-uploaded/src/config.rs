pub struct Config {
    pub database_url: String,
    pub bucket_name: String,
    pub kms_key_id: String,
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} IS NOT SET IN THE ENV"))
}

impl Config {
    pub fn init() -> Self {
        Self {
            database_url: env("DATABASE_URL"),
            bucket_name: env("AWS_S3_BUCKET_NAME"),
            kms_key_id: env("AWS_KMS_KEY_ID"),
        }
    }
}
