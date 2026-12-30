use std::sync::Arc;

use app::{App, shell};
use axum::routing::{get, post};
use db::{files::FilesRepo, sessions::SessionRepo, users::UserRepo};
use leptos::context::provide_context;
use services::{
    files::FileService, kms::Kms, s3_bucket::S3BucketService, session::SessionService,
    sqs::SqSService, users::UserService,
};

use crate::{
    auth::AuthService,
    config::Config,
    routes::{
        auth::{callback, login, logout},
        files::download_file,
        health::health,
    },
    state::AppState,
};

mod auth;
mod config;
mod middleware;
mod routes;
mod state;

#[tokio::main]
async fn main() {
    use axum::Router;
    use leptos::logging::log;
    use leptos_axum::{LeptosRoutes, generate_route_list};

    dotenvy::dotenv().ok();

    let config = Config::init();
    let leptos_options = config.leptos_options.clone();
    let addr = leptos_options.site_addr;

    let database = db::Database::connect(config.database_url.as_str(), true, 10)
        .await
        .expect("failed to connect to db");

    //IAM tokens last 15 mins, give a new token every 10 mins
    let refresher = database.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(600));
        loop {
            tick.tick().await;
            if let Err(e) = refresher.refresh_token().await {
                eprintln!("failed to refresh db token: {e}");
            }
        }
    });

    let users = UserService::new(UserRepo::new(database.pool.clone()));
    let s3_service = S3BucketService::new(config.s3_config.bucket_name.clone()).await;
    let sqs_file_queue = SqSService::new(config.sqs_file_queue.queue_url.clone()).await;
    let kms_service = Kms::new(config.kms_config.key_name.clone()).await;
    let file_service = FileService::new(
        Arc::new(FilesRepo::new(database.pool.clone())),
        Arc::new(s3_service),
        Arc::new(kms_service),
        Arc::new(sqs_file_queue),
    );
    let session = SessionService::new(SessionRepo::new(database.pool)); // pool stops here
    let auth = AuthService::new(&config.cognito, users.clone(), session.clone()).await;

    let state = AppState {
        config,
        auth,
        file_service: file_service.clone(),
    };

    // Generate the list of routes in your Leptos App
    let routes = generate_route_list(App);

    let app = Router::new()
        .route("/healthz", get(health))
        .route("/auth/login", get(login))
        .route("/auth/callback", get(callback))
        .route("/auth/logout", post(logout))
        .route("/api/files/{file_id}/download", get(download_file))
        .leptos_routes_with_context(
            &state,
            routes,
            move || {
                provide_context(session.clone());
                provide_context(users.clone());
                provide_context(file_service.clone());
            },
            move || shell(leptos_options.clone()),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::session,
        ))
        .layer(axum::extract::DefaultBodyLimit::max(100 * 1024 * 1024))
        .fallback(leptos_axum::file_and_error_handler::<AppState, _>(shell))
        .with_state(state);

    // run our app with hyper
    // `axum::Server` is a re-export of `hyper::Server`
    log!("listening on http://{}", &addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app.into_make_service())
        .await
        .unwrap();
}
