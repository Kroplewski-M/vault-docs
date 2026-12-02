use domain::files::UserFile;
use leptos::prelude::*;

use crate::components::{file_preview::FilePreview, svg::empty_files::EmptyFilesIcon};

#[component]
pub fn FileView(files: Resource<Result<Vec<UserFile>, ServerFnError>>) -> impl IntoView {
    view! {
        <Suspense fallback=|| {
            view! {
                <div class="files" aria-busy="true" aria-label="Loading files">
                    {(0..8).map(|_| view! { <div class="file skeleton"></div> }).collect_view()}
                </div>
            }
        }>
            {move || Suspend::new(async move {
                match files.await {
                    Ok(files) => {
                        view! {
                            {if !files.is_empty() {
                                view! {
                                    <div class="files">
                                        {files
                                            .into_iter()
                                            .map(|f| view! { <FilePreview file=f /> })
                                            .collect_view()
                                            .into_any()}
                                    </div>
                                }
                                    .into_any()
                            } else {

                                view! {
                                    <div class="empty_files">
                                        <EmptyFilesIcon />
                                        <p>"No Files Added"</p>
                                        <small>"Drag files anywhere or click Upload files"</small>
                                    </div>
                                }
                                    .into_any()
                            }}
                        }
                            .into_any()
                    }
                    Err(e) => view! { <p>"Error: " {e.to_string()}</p> }.into_any(),
                }
            })}
        </Suspense>
    }
}
