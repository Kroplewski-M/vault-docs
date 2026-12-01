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
    let show_info = RwSignal::new(false);
    view! {
        <div title=name.clone() class="file" on:click=move |_| show_info.set(true)>
            <FileIcon file_name=name.clone() />
            <p>{name.clone()}</p>
        </div>
        <Modal open=show_info>
            <div class="file-info">
                <h3>"File Information"</h3>
                <hr />
                <FileIcon file_name=name.clone() />
                <p>"Name: "{name.clone()}</p>
                <p>"Size: "{format_size(file.size)}</p>
                <div class="flex-reverse">
                    <button class="button-danger">"Delete"</button>
                    <button class="button-default">"Download"</button>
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
