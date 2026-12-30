use aws_config::{BehaviorVersion, SdkConfig};
use aws_sdk_rds::{
    auth_token::{self, AuthTokenGenerator},
    error::BoxError,
};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

pub mod files;
pub mod sessions;
pub mod users;

#[derive(Clone)]
pub struct Database {
    pub pool: PgPool,
    options: PgConnectOptions,
    aws: Option<SdkConfig>, // Some = IAM auth
}

impl Database {
    pub async fn connect(url: &str, iam: bool, max_connections: u32) -> Result<Self, BoxError> {
        let options: PgConnectOptions = url.parse()?;
        let aws = if iam {
            Some(aws_config::load_defaults(BehaviorVersion::latest()).await)
        } else {
            None
        };
        let first = match &aws {
            Some(aws) => with_token(&options, aws).await?,
            None => options.clone(),
        };
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .connect_with(first)
            .await?;
        Ok(Self { pool, options, aws })
    }

    /// New connections use the new token; open ones are unaffected.
    pub async fn refresh_token(&self) -> Result<(), BoxError> {
        if let Some(aws) = &self.aws {
            self.pool
                .set_connect_options(with_token(&self.options, aws).await?);
        }
        Ok(())
    }
}

async fn with_token(o: &PgConnectOptions, aws: &SdkConfig) -> Result<PgConnectOptions, BoxError> {
    let cfg = auth_token::Config::builder()
        .hostname(o.get_host())
        .port(o.get_port().into())
        .username(o.get_username())
        .build()?;
    let token = AuthTokenGenerator::new(cfg).auth_token(aws).await?;
    Ok(o.clone().password(token.as_str()))
}
