use crate::{
    components::{modal::Modal, svg::logout::LogoutIcon},
    server_functions::user::get_user_email,
};
use leptos::prelude::*;

#[component]
pub fn Profile() -> impl IntoView {
    let user = Resource::new(|| (), |_| get_user_email());
    let show_logout = RwSignal::new(false);
    view! {
        <h1>"Profile"</h1>
        <Transition fallback=|| ()>
            {move || Suspend::new(async move {
                match user.await {
                    Ok(email) => view! { <p>"Email: "{email}</p> }.into_any(),
                    Err(_) => view! { <p>"error fetching email"</p> }.into_any(),
                }
            })}
        </Transition>
        <button on:click=move |_| show_logout.set(true) class="button-default">
            "Log out"
        </button>
        <Modal open=show_logout>
            <form method="post" action="/auth/logout" class="modal-content">
                <header class="modal-header">
                    <div class="modal-icon">
                        <LogoutIcon />
                    </div>
                    <div class="modal-title">
                        <h3>"Log out?"</h3>
                        {move || {
                            user.get()
                                .and_then(Result::ok)
                                .flatten()
                                .map(|email| {
                                    view! {
                                        <p class="modal-subtitle">
                                            "You're signed in as " <span>{email}</span>
                                        </p>
                                    }
                                })
                        }}
                    </div>
                </header>
                <div class="modal-actions">
                    <button type="button" class="button-ghost" on:click=move |_| show_logout.set(false)>
                        "Cancel"
                    </button>
                    <button type="submit" class="button-default">
                        "Log out"
                    </button>
                </div>
            </form>
        </Modal>
    }
}
