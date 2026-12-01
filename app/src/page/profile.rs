use crate::{components::modal::Modal, server_functions::user::get_user_email};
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
            "logout"
        </button>
        <Modal open=show_logout>
            <form method="post" action="/auth/logout">
                <h3 class="text-center">Are you sure you want to log out?</h3>
                <button type="submit" class="button-default button-right">
                    "logout"
                </button>
            </form>
        </Modal>
    }
}
