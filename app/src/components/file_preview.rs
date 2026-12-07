use std::path::Path;

use domain::{files::UserFile, helpers::format_size};
use leptos::prelude::*;

use crate::components::{
    modal::Modal,
    svg::{md::MdIcon, pdf::PdfIcon, txt::TxtIcon},
};

#[component]
pub fn FilePreview(file: UserFile) -> impl IntoView {
    let name = file.full_name.clone();
    let ext = Path::new(&name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("file")
        .to_uppercase();
    let show_info = RwSignal::new(false);
    view! {
        <button type="button" title=name.clone() class="file" on:click=move |_| show_info.set(true)>
            <FileIcon file_name=name.clone() />
            <span class="file-name">{name.clone()}</span>
            <small>{format_size(file.size)}</small>
        </button>
        <Modal open=show_info>
            <div class="modal-content">
                <header class="modal-header">
                    <div class="modal-icon">
                        <FileIcon file_name=name.clone() />
                    </div>
                    <div class="modal-title">
                        <h3 title=name.clone()>{name.clone()}</h3>
                        <span class="file-info-badge">{ext.clone()}</span>
                    </div>
                </header>
                <dl class="file-info-details">
                    <div>
                        <dt>"Size"</dt>
                        <dd>{format_size(file.size)}</dd>
                    </div>
                    <div>
                        <dt>"Type"</dt>
                        <dd>{ext.clone()}</dd>
                    </div>
                </dl>
                <div class="modal-actions">
                    <button class="button-ghost-danger">"Delete"</button>
                    <a
                        href=format!("/api/files/{}/download", file.id)
                        download
                        class="button-default"
                    >
                        "Download"
                    </a>
                </div>
            </div>
        </Modal>
    }
}

#[component]
pub fn FileIcon(file_name: String) -> impl IntoView {
    let file_ext = Path::new(&file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();
    view! {
        {if file_ext == "pdf" {
            view! { <PdfIcon /> }.into_any()
        } else if file_ext == "txt" {
            view! { <TxtIcon /> }.into_any()
        } else if file_ext == "md" {
            view! { <MdIcon /> }.into_any()
        } else {
            view! { <span></span> }.into_any()
        }}
    }
}
